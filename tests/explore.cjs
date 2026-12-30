// Run from the repository root with Playwright available. See Working on Bloom.
const { chromium } = require("playwright");
const { spawn, execFileSync } = require("node:child_process");
const { once } = require("node:events");
const { mkdirSync, mkdtempSync, readFileSync, writeFileSync, cpSync, rmSync } = require("node:fs");
const { resolve, join } = require("node:path");
const { tmpdir } = require("node:os");
const assert = require("node:assert/strict");

const target = resolve(process.env.CARGO_TARGET_DIR || "target");
const wasm = dir => join(dir, "wasm32-wasip2/debug");
const read = file => readFileSync(file, "utf8");

async function inspect(browser, paths, changed) {
  const server = spawn(join(target, "debug/bloom"), ["serve", "--port", "0", ...paths],
    { stdio: ["ignore", "pipe", "inherit"], timeout: 60000 });
  const page = await browser.newPage();
  page.setDefaultTimeout(4000);
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  try {
    const [line] = await Promise.race([
      once(server.stdout, "data"),
      once(server, "exit").then(code => { throw Error("Server exited: " + code); }),
    ]);
    const url = line.toString().match(/http:\/\/\S+/)[0];
    const api = await (await page.request.get(url + "/api/vocabulary")).json();
    assert.deepEqual(api.flora, ["core","demo", "mermaid", "rust"]);
    assert.deepEqual(api.contexts["core.code"].supported_by, ["core.intent","demo.chart","mermaid.flowchart"]);
    assert.deepEqual(api.contexts["core.code"].used_by, ["rust.function"]);
    const expected = {
      "core.intent": null,
      "core.spec-requirement": "core/src/requirement.json",
      "rust.function": "rust/src/function.json",
      "demo.functions": null,
      "demo.bundle": null,
      "demo.item": null,
      "demo.outline": null,
      "demo.chart": "demo/src/chart.json",
      "rust.struct": "rust/src/struct.json",
      "mermaid.flowchart": "mermaid/src/flowchart.json",
      "mermaid.sequence-diagram": "mermaid/src/sequence.json",
    };

    assert.deepEqual(Object.keys(api.kinds), Object.keys(expected).sort());
    await page.goto(url);
    const main = page.locator("main");
    const follow = name => main.getByRole("link", {name, exact:true}).first().click();
    await main.getByRole("heading", { name:"Loaded flora" }).waitFor();
    assert.deepEqual(await main.locator("article > h2 a").allTextContents(), api.flora);
    for (const [id, ctx] of Object.entries(api.contexts)) {
      await main.getByRole("heading", { name:"Loaded flora" }).waitFor();
      if (ctx.implicit) await main.locator("details").evaluateAll(items => items.forEach(item => item.open = true));
      await follow("#"+id);
      await main.getByRole("heading", { name:"#"+id, exact:true }).waitFor();
      const sets = main.locator("section .links");
      assert.deepEqual(await sets.nth(0).locator("a").allTextContents(), ctx.supported_by);
      assert.deepEqual(await sets.nth(1).locator("a").allTextContents(), ctx.used_by);
      await page.getByText("All flora").click();
    }
    for (const [id, file] of Object.entries(expected)) {
      const grammar = file ? JSON.parse(read("flora/" + file)) : api.kinds[id].grammar;
      assert.deepEqual(api.kinds[id].grammar, grammar);
      await follow(id);
      await main.getByRole("heading", { name:id, exact:true }).waitFor();
      if (!changed) await main.locator("output.valid").waitFor();
      assert.deepEqual(await main.locator(".rule strong").allTextContents(), Object.keys(grammar?.rules ?? {}));
      const links = main.locator(".links");
      for (const [index, field] of ["uses", "supports"].entries()) {
        assert.deepEqual(await links.nth(index).locator("a").allTextContents(),
          api.kinds[id][field].map(name => "#" + name));
      }
      if (grammar) {
        await main.getByText("Raw JSON", {exact:true}).click();
        assert.deepEqual(JSON.parse(await main.locator(".grammar pre").innerText()), grammar);
      } else await main.getByText("No grammar supplied", {exact:false}).first().waitFor();
      await page.getByText("All flora").click();
    }
    if (!changed) {
      await follow("demo.bundle");
      await main.locator("output.valid").waitFor();
      await main.locator(".properties").getByRole("button",{name:/demo.item load/}).click();
      await main.getByText("preview",{exact:true}).waitFor();
      await main.getByRole("button",{name:"Buds",exact:true}).click();
      await main.locator(".declarations").getByRole("button",{name:/demo.item load/}).click();
      await main.getByText("summary",{exact:true}).waitFor();
      await main.getByRole("button",{name:"Syntax",exact:true}).click();
      await main.locator('.result > .tree button[title="load"].token').click();
      assert.equal(await main.locator("#source").evaluate(e=>e.value.slice(e.selectionStart,e.selectionEnd)),"load");
      await page.getByText("All flora").click();
    }
    await follow("rust.function");
    const editor = main.locator("#source");
    const keyword = changed ? "fun" : "fn";
    const source = keyword + " load() {\n  flowchart { a[🌿] --> finish }\n}";
    await editor.fill(source);
    await main.locator("output.valid").waitFor();
    const response = await page.request.post(url + "/api/parse", {data:{kind:"rust.function",source}});
    const {valid, records, declarations} = await response.json();

    const [root, child] = declarations;
    assert.equal(root.name, "load");
    assert.deepEqual(root.buds, [child.identity]);
    assert.equal(child.parent, root.identity);
    assert.equal(child.name, null);
    assert.equal(child.context, "core.code");
    assert.equal(child.kind, "mermaid.flowchart");
    const exported = text => changed ? "Guest: " + text : text;
    assert.equal(child.contents, exported("a[🌿] --> finish"));
    assert.ok(root.contents.endsWith("mermaid.flowchart: " + child.contents));
    assert.equal(root.syntax.find(s=>s.embedded).embedded, child.identity);
    assert.equal(await main.locator('[data-capture="function"]').textContent(),"load");
    assert.equal(await main.locator('[data-capture="string"]').textContent(),"🌿");
    const props = main.locator(".properties");
    assert.equal(await main.locator(".example .switch [aria-pressed=true]").innerText(),"Properties");
    assert.deepEqual(root.properties.body, [{$declaration:child.identity}]);
    assert.match(await props.innerText(), /Rust function/);
    await props.getByText("Parameters", {exact:true}).waitFor();
    await props.getByRole("button", {name:/mermaid.flowchart/}).click();
    await props.getByText("Edges",{exact:true}).waitFor();
    await props.getByRole("button", {name:/Back/}).click();
    await props.getByText("Parameters",{exact:true}).waitFor();
    await main.getByRole("button", {name:"Buds", exact:true}).click();
    await main.locator(".declarations button").filter({hasText:"mermaid.flowchart"}).click();
    assert.equal(await main.locator(".properties .contents").textContent(),child.contents);
    assert.equal(await main.locator(".properties a").last().textContent(),"#core.code");
    await main.getByText("Show in syntax →").click();
    assert.equal(await editor.evaluate(e => e.value.slice(e.selectionStart,e.selectionEnd)), "flowchart { a[🌿] --> finish }");
    const parse = async (kind, source) => (await page.request.post(url + "/api/parse", {data:{kind,source}})).json();
    if (changed) {
      // This guest exposes a partial generated declaration only in a nested property.
      const preview = await parse("rust.function", "fun preview(path: Path) {}");
      assert.equal(preview.valid, true);
      assert.deepEqual(preview.diagnostics, []);
      assert.equal(preview.declarations.length, 1);
      const [fn, hidden] = preview.records;
      assert.deepEqual(fn.buds, []);
      assert.ok(fn.syntax.every(s => !s.embedded));
      assert.equal(hidden.partial, true);
      assert.equal(fn.properties.preview.items[0].$declaration, hidden.identity);
      await editor.fill("fun preview(path: Path) {}");
      await main.locator("output.valid").waitFor();
      await main.getByRole("button", {name:"Properties", exact:true}).click();
      await props.getByText("Path", {exact:true}).waitFor();
      await props.getByRole("button", {name:/rust.struct Hidden/}).click();
      await props.getByText("Rust struct", {exact:true}).waitFor();
      await main.getByRole("button", {name:"Buds", exact:true}).click();
      await main.getByText("No logical buds.").waitFor();
    }
    const ambiguous = keyword + " f() {\n  flowchart { start --> finish }\n}";
    const conflict = await parse("rust.function", ambiguous);
    assert.deepEqual(conflict.diagnostics[0].candidates, ["demo.chart","mermaid.flowchart"]);
    assert.equal(conflict.records[1].alternatives.length,2);
    await editor.fill(ambiguous);
    await main.getByRole("button", {name:"Syntax", exact:true}).click();
    await main.locator(".diagnostic").click();
    assert.match(await main.locator(".diagnostic").textContent(), /demo.chart, mermaid.flowchart/);
    assert.equal(await editor.evaluate(e=>e.value.slice(e.selectionStart,e.selectionEnd)), "flowchart { start --> finish }");
    const selected = await parse("rust.function", ambiguous.replace("flowchart { start --> finish }",":::{bloom} mermaid.flowchart\n  flowchart { start --> finish }\n  :::"));
    assert.equal(selected.declarations[1].kind, "mermaid.flowchart");
    const same = "flowchart { a[🌿] --> b }";
    const duplicates = keyword+" f() {\n  "+same+"\n\n  "+same+"\n}";
    const repeated = await parse("rust.function", duplicates);

    assert.deepEqual(repeated.records.map(p=>p.parent),[null,1,1]);
    assert.deepEqual(repeated.records.slice(1).sort((a,b)=>a.start-b.start).map(p=>p.start),
      [Buffer.from(duplicates).indexOf(same),Buffer.from(duplicates).lastIndexOf(same)]);
    assert.equal((await parse("rust.function", duplicates.replace("\n\n","\n"))).valid,false);
    const pairSource = keyword+" f() {\n  flowchart { a --> b }\n\n  flowchart { c --> d }\n}";
    const pair = await parse("rust.function", pairSource);

    // The disposable Rust guest returns its buds in reverse syntax order.
    assert.deepEqual(pair.declarations[0].buds, changed ? [3,2] : [2,3]);
    assert.deepEqual(pair.declarations.slice(1).map(d => d.contents),
      (changed ? ["c --> d","a --> b"] : ["a --> b","c --> d"]).map(exported));
    await editor.fill(pairSource);
    await main.locator("output.valid").waitFor();
    await main.getByRole("button", {name:"Buds", exact:true}).click();
    const buds = main.locator(".declarations button").filter({hasText:"mermaid.flowchart"});
    await buds.first().click();
    assert.equal(await main.locator(".properties .contents").textContent(),pair.declarations[1].contents);
    await main.getByText("Show in syntax →").click();
    assert.equal(await editor.evaluate(e=>e.value.slice(e.selectionStart,e.selectionEnd)),
      changed ? "flowchart { c --> d }" : "flowchart { a --> b }");
    await editor.fill(source);
    await main.locator("output.valid").waitFor();
    const broken = await parse("rust.function", keyword+" f(");
    assert.equal(broken.valid,false);
    assert.equal(broken.declarations[0].partial,true);
    const req = await parse("core.spec-requirement","req config {\n    ''Save 🌿.''\n}");
    assert.equal(req.declarations[0].contents,"Save 🌿.");
    assert.equal(req.declarations[0].name,"config");
    assert.deepEqual(api.contexts["core.requirement-body"].used_by, ["core.spec-requirement"]);
    const extended = await parse("core.spec-requirement",
      "req config {\n    ''Save settings.''\n\n    flowchart { a --> b }\n}");
    assert.equal(extended.valid, changed);
    if (changed) {
      assert.equal(extended.declarations[1].kind,"mermaid.flowchart");
    }
    assert.equal(valid, true);
    const chart = records.find(n => n.kind === "mermaid.flowchart");
    assert.equal(Buffer.from(source).subarray(chart.start,chart.end).toString(), "flowchart { a[🌿] --> finish }");

    await main.locator('.tree button[title="finish"].token').last().click();
    assert.equal(await editor.evaluate(e => e.value.slice(e.selectionStart,e.selectionEnd)), "finish");
    await editor.fill(keyword + " load() {");
    await main.locator("output.invalid").waitFor();
    await main.locator(".problem").first().waitFor();
    await editor.fill(source);
    await main.locator("output.valid").waitFor();
    assert.equal(await main.locator(".problem").count(), 0);
    const rule = await main.locator("#rule-function").innerText();
    assert.ok(rule.includes('"fn"'), rule);
    assert.match(rule, /\("pub" \| ε\).*identifier parameters.*"->" identifier.*body/s);
    await follow("body");
    await main.locator("#rule-body.selected").waitFor();
    assert.equal(await editor.inputValue(), source);
    await follow("#core.code");
    await main.getByText("rust.function", {exact:true}).waitFor();
    await follow("mermaid.flowchart");
    assert.match(await main.locator("#rule-edge").innerText(), /node \("-->" \| "---"\) node/);
    await follow("#core.code");
    await follow("rust.function");
    await main.locator("#rule-function").waitFor();
    const shorthand = "functions load, save, reset";
    const expansion = await parse("demo.functions", shorthand);
    assert.equal(expansion.valid,!changed);
    if (changed) {
      // Only the guest parser changed. The documented grammar still says fn.
      assert.equal(expansion.declarations[1].kind,"error");
      assert.equal(expansion.diagnostics[0].message,"Expected rust.function");
    } else {
      const generated = await parse("demo.functions", "functions nested with charts");
      const [, generatedFn, generatedChart] = generated.declarations;
      assert.equal(generatedChart.kind, "mermaid.flowchart");
      assert.equal(generatedChart.generated.source, "flowchart { a --> b }");
      assert.equal(generatedChart.generated.source_id, generatedFn.generated.source_id);
      assert.equal(generatedChart.parent, generatedFn.identity);
      const [group, ...functions] = expansion.declarations;
      assert.equal(group.generated, null);
      assert.deepEqual(group.buds, [2,3,4]);
      assert.deepEqual(functions.map(f=>f.name), ["load","save","reset"]);
      for (const f of functions) {
        assert.equal(f.parent, group.identity);
        assert.equal(f.kind, "rust.function");
        assert.equal(f.generated.source, "fn "+f.name+"() {}");
      }
      await page.getByText("All flora").click();
      await follow("demo.functions");
      await main.locator("output.valid").waitFor();
      await main.getByRole("button", {name:"Buds", exact:true}).click();
      await main.getByRole("button", {name:/rust.function save .*Generated/}).click();
      assert.equal(await main.getByText("Show in syntax →").count(),0);
      await main.locator(".properties summary").first().click();
      const generatedEditor = main.getByLabel("Generated source");
      assert.equal(await generatedEditor.inputValue(), "fn save() {}");
      await main.locator('.properties .tree button[title="save"]').click();
      assert.equal(await generatedEditor.evaluate(e=>e.value.slice(e.selectionStart,e.selectionEnd)), "save");
      assert.equal(await main.locator("#source").inputValue(), shorthand);
    }
    assert.deepEqual(errors, []);
  } finally {
    server.kill();
    await page.close();
  }
}

async function workspaceInspection(browser) {
  const cwd = mkdtempSync(resolve(".workspace-test-"));
  writeFileSync(join(cwd,"Bloom.toml"), '[flora]\nrust = { path = "../flora/rust" }\nmermaid = { path = "../flora/mermaid" }\ndemo = { path = "../flora/demo" }\nmarkdown = { path = "../flora/markdown" }');
  const source = "req config {\r\n    ''Save 🌿.''\r\n}\r\n\r\nfn load() {\r\n    flowchart { start --> done }\r\n}";
  writeFileSync(join(cwd,"spec.bloom"),source);
  writeFileSync(join(cwd,"target.bloom"),"outline storage.rs impl[Config] fn[load]");
  writeFileSync(join(cwd,"storage.rs"),"// 🌿\nimpl Config {\n    pub fn load() {}\n}");
  writeFileSync(join(cwd,"comment.rs"), "/// 🌿\r\n/// :::{bloom}\r\n/// req documented {\r\n//     ''Keep 🌿.''\r\n/// }\r\n/// :::\r\nfn documented_fn() {}");
  mkdirSync(join(cwd,"docs"));
  writeFileSync(join(cwd,"docs/guide.md"),"# Guide\n\n```rust\nfn example() {}\n```\n\n:::{bloom}\nreq guide {\n    ''Use the guide.''\n}\n:::");
  const binary = join(target,"debug/bloom");
  const server = spawn(binary, ["serve","--port","0"], {cwd,stdio:["ignore","pipe","inherit"],timeout:60000});
  const page = await browser.newPage();
  page.setDefaultTimeout(5000);
  try {
    const [line] = await Promise.race([once(server.stdout,"data"),once(server,"exit").then(code => {throw Error("Server exited: "+code);})]);
    const url = line.toString().match(/http:\/\/\S+/)[0];
    const api = await (await page.request.get(url+"/api/workspace")).json();
    assert.deepEqual(api,JSON.parse(execFileSync(binary,["inspect"],{cwd,encoding:"utf8"})));
    await page.goto(url);
    const main = page.locator("main");
    const nav = page.locator("nav");
    const mode = name => nav.getByRole("button",{name,exact:true}).click();
    const choose = name => nav.getByRole("link",{name,exact:true}).click();
    await nav.locator('.files [aria-current]').waitFor();
    assert.equal(await nav.locator('.files [aria-current]').innerText(),"/");
    assert.equal(await main.innerText(),"");
    await choose("storage.rs");
    await main.locator(".outline-items a").filter({hasText:"load"}).click();
    await main.locator("mark").waitFor();
    assert.equal(await main.locator("mark").textContent(),"pub fn load() {}");
    assert.match(await main.locator(".outline-source").innerText(),/🌿/);
    await mode("Project");
    await mode("Workspace");
    assert.equal(await main.locator("mark").textContent(),"pub fn load() {}");
    await choose("docs");
    await main.locator(".outline-source").waitFor({state:"detached"});
    assert.equal(await main.innerText(),"");
    await mode("Declarations");
    assert.equal(await nav.locator(".roots > div").count(),5);
    await choose("documented");
    await main.getByRole("button",{name:"Syntax",exact:true}).click();
    await main.locator(".tree .token").filter({hasText:"string"}).click();
    assert.equal(await main.locator("#source").evaluate(t=>t.value.slice(t.selectionStart,t.selectionEnd)),"Keep 🌿.");
    await main.getByRole("link",{name:"In documented_fn",exact:true}).click();
    await main.locator(".section-declarations a").filter({hasText:"documented · line 3"}).waitFor();
    await mode("Declarations");
    await choose("storage.rs");
    await main.locator(".outline-reference").filter({hasText:"fn[load]"}).click();
    await main.locator(".outline-items [aria-current]").getByText("fn",{exact:true}).waitFor();
    assert.match(await main.locator(".outline-source").innerText(),/pub fn load/);
    assert.equal(await main.locator(".outline-meta > code").textContent(),"impl[Config] fn[load]");
    await main.getByText("Hashes and source range").click();
    const metadata = await main.locator(".outline-meta").innerText();
    const methodItem = api.outlines["storage.rs"].items[2];
    for (const value of [methodItem.content_hash, ...Object.values(methodItem.fingerprints)]) assert.ok(metadata.includes(value));
    await main.locator(".regions button").filter({hasText:"Name"}).click();
    assert.equal(await main.locator("mark").textContent(),"load");
    await main.locator(".outline-items a").filter({hasText:"Config"}).click();
    await main.locator(".regions button").filter({hasText:"comment"}).click();
    assert.equal(await main.locator("mark").first().textContent(),"// 🌿");
    await choose("guide.md");
    assert.equal(api.outlines["docs/guide.md"].items[0].provider, "markdown.file");
    await main.locator(".outline-items a").filter({hasText:/heading\s+Guide/}).click();
    await main.locator(".regions button").filter({hasText:"Name"}).click();
    assert.equal(await main.locator("mark").textContent(),"Guide");
    await main.locator(".section-declarations a").filter({hasText:"guide · line 8"}).click();
    await main.getByRole("heading",{name:"guide",exact:true}).waitFor();
    assert.match(await main.locator("#source").inputValue(),/Use the guide/);
    await main.getByRole("link",{name:"In Guide",exact:true}).click();
    await main.locator(".outline-items a").filter({hasText:"example"}).click();
    assert.match(await main.locator(".outline-source").innerText(),/fn example/);
    await mode("Declarations");
    await choose("All declarations");
    await main.getByRole("searchbox").fill("load");
    assert.equal(await main.locator(".roots > div").count(),1);
    await main.getByRole("searchbox").fill("");
    await main.getByRole("combobox",{name:"Declaration kind"}).selectOption("rust.function");
    assert.equal(await main.locator(".roots > div").count(),1);
    await main.getByLabel("Flora",{exact:true}).selectOption("core");
    assert.equal(await main.locator(".roots > div").count(),0);
    await main.getByLabel("Flora",{exact:true}).selectOption("");
    await main.getByLabel("Source file",{exact:true}).selectOption("spec.bloom");
    await main.getByRole("link",{name:"load",exact:true}).click();
    const text=main.locator("#source");
    assert.equal(await text.inputValue(),source.replaceAll("\r",""));
    await main.locator(".properties .property-title").waitFor();
    await main.locator(".tree .active").waitFor({state:"attached"});
    assert.equal(await main.locator(".line-numbers").textContent(),"1\n2\n3\n4\n5\n6\n7");
    const viewport = main.locator(".file-source");
    assert.equal(await viewport.evaluate(el=>el.scrollTop / parseFloat(getComputedStyle(el).lineHeight)),4);
    await viewport.evaluate(el=>el.scrollTop=0);
    assert.equal(await viewport.evaluate(el=>el.scrollTop),0);
    await main.getByRole("button",{name:"Buds",exact:true}).click();
    await main.getByRole("button",{name:/mermaid.flowchart/}).click();
    await main.getByText("Show in syntax",{exact:false}).click();
    assert.equal(await text.evaluate(t=>t.value.slice(t.selectionStart,t.selectionEnd)),"flowchart { start --> done }");
    await main.getByRole("link",{name:"rust.function",exact:true}).click();
    await main.getByRole("heading",{name:"Grammar",exact:true}).waitFor();
    await main.getByText("View instances").click();
    await main.getByRole("link",{name:"load",exact:true}).waitFor();
    assert.equal(await main.locator(".roots > div").count(),1);
    await mode("Project");
    await choose("rust");
    await main.getByRole("link",{name:"rust.file"}).click();
    await main.getByRole("heading",{name:"rust.file"}).waitFor();
    // Exercise different landing destinations against one immutable snapshot.
    let start;
    await page.route("**/api/workspace", route => route.fulfill({json:{...api,start_page:start}}));
    const reopen = async (target,hash="") => {
      start=target;
      await page.goto("about:blank");
      await page.goto(url+hash);
      await nav.locator(".files [aria-current]").waitFor();
    };
    await reopen({path:"docs",target:null});
    assert.equal(await nav.locator(".files [aria-current]").innerText(),"docs");
    assert.equal(await main.innerText(),"");
    const method={path:"storage.rs",target:2};
    await reopen(method);
    assert.equal(await main.locator("mark").textContent(),"pub fn load() {}");
    await reopen(method,"/#/outline/docs%2Fguide.md/0");
    assert.match(await main.locator(".outline-source").innerText(),/Guide/);
    await reopen({address:"missing.rs",error:"Missing file",target:null});
    assert.match(await nav.getByRole("alert").innerText(),/missing.rs/);
    assert.equal(await main.innerText(),"");
  } finally {
    server.kill();
    await page.close();
    rmSync(cwd,{recursive:true,force:true});
  }
}

async function test() {
  const browser = await chromium.launch();
  const temp = mkdtempSync(join(tmpdir(), "bloom-test-"));
  try {
    const component = name => join(wasm(target),"bloom_"+name+".wasm");
    await workspaceInspection(browser);
    await inspect(browser, ["core","rust","mermaid","demo"].map(component), false);
    // Rebuild disposable guests. Leave both the original sources and host intact.
    for (const dir of ["wit", "flora/sdk", "flora/rust", "flora/mermaid", "crates/bloom-outline"]) cpSync(dir, join(temp,dir), {recursive:true});
    writeFileSync(join(temp,"Cargo.toml"), '[workspace]\nmembers=["flora/*"]\nresolver="3"\n');
    cpSync("Cargo.lock",join(temp,"Cargo.lock"));
    const edit = (name, transform) => {
      const path = join(temp,"flora/rust/src",name);
      const old = read(path), next = transform(old);
      assert.notEqual(old, next);
      writeFileSync(path, next);
    };
    edit("lib.rs", s => s.replace('p.require("fn",', 'p.require("fun",')
      .replace("p.instance.children = buds.into();", `
        if p.instance.name.as_deref() == Some("preview") {
            let item = p.bloom.parse_declaration(&VocabularyKind::qualified("rust.struct")?,
                &p.bloom.generated_source("struct Hidden {"));
            p.instance.properties.push(("preview".into(), Property::Object(vec![
                ("items".into(), Property::List(vec![Property::Declaration(item)]))
            ])));
        }
        p.instance.children = buds.into();`)
      .replace("p.instance.children = buds.into();","buds.reverse(); p.instance.children = buds.into();"));
    const guest = join(temp,"flora/mermaid/src/lib.rs");
    writeFileSync(guest,read(guest).replace('("core", "code")', '("core", "code"), ("core", "requirement-body")')
      .replace("statement(p, start);", 'statement(p, start); p.instance.contents.insert_str(0,"Guest: ");'));
    execFileSync("cargo", ["build","--offline","--target","wasm32-wasip2","-p","bloom-rust","-p","bloom-mermaid"],
      { cwd:temp, env:{...process.env,WASI_SDK_PATH:process.env.WASI_SDK_PATH || resolve(".bloom-tools/wasi-sdk-35.0"),CARGO_TARGET_DIR:join(temp,"target")}, stdio:"inherit" });
    await inspect(browser, [join(wasm(join(temp,"target")),"bloom_rust.wasm"),
      join(wasm(join(temp,"target")),"bloom_mermaid.wasm"), component("core"),component("demo")], true);
    console.log("Vocabulary, browser navigation and component replacement passed.");
  } finally {
    await browser.close();
    rmSync(temp, {recursive:true,force:true});
  }
}
test().catch(error => { console.error(error); process.exitCode = 1; });
