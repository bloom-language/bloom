// Run from the repository root with Playwright available. See Working on Bloom.
const { chromium } = require("playwright");
const { spawn, execFileSync } = require("node:child_process");
const { once } = require("node:events");
const { mkdtempSync, readFileSync, writeFileSync, cpSync, rmSync } = require("node:fs");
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
    assert.deepEqual(api.contexts["core.code"].supported_by, ["demo.chart","mermaid.flowchart"]);
    assert.deepEqual(api.contexts["core.code"].used_by, ["rust.function"]);
    const expected = {
      "core.spec-requirement": "core/src/requirement.json",
      "rust.function": "rust/src/function.json",
      "demo.functions": null,
      "demo.chart": "demo/src/chart.json",
      "rust.struct": "rust/src/struct.json",
      "mermaid.flowchart": "mermaid/src/flowchart.json",
      "mermaid.sequence-diagram": "mermaid/src/sequence.json",
    };
    if (changed) expected["rust.flowchart"] = "rust/src/struct.json";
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
      if (changed && id === "rust.function") grammar.rules.function.members[1].value = "fun";
      if (id === "rust.flowchart") swapName(grammar);
      if (changed && id === "mermaid.flowchart") addNestedStruct(grammar);
      assert.deepEqual(api.kinds[id].grammar, grammar);
      await follow(id);
      await main.getByRole("heading", { name:id, exact:true }).waitFor();
      if (!changed) await main.locator("output.valid").waitFor();
      assert.deepEqual(await main.locator(".rule strong").allTextContents(), Object.keys(grammar.rules));
      const links = main.locator(".links");
      for (const [index, field] of ["uses", "supports"].entries()) {
        assert.deepEqual(await links.nth(index).locator("a").allTextContents(),
          api.kinds[id][field].map(name => "#" + name));
      }
      await main.getByText("Raw JSON", {exact:true}).click();
      assert.deepEqual(JSON.parse(await main.locator("pre").innerText()), grammar);
      await page.getByText("All flora").click();
    }
    await follow("rust.function");
    const editor = main.locator("textarea");
    const keyword = changed ? "fun" : "fn";
    const source = keyword + " load() {\n  flowchart { a[🌿] --> finish }\n}";
    await editor.fill(source);
    await main.locator("output.valid").waitFor();
    const response = await page.request.post(url + "/api/parse", {data:{kind:"rust.function",source}});
    const {valid, nodes, declarations, construction_error} = await response.json();
    assert.equal(construction_error, null);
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
    assert.equal(nodes[child.node].kind, child.kind);
    await main.getByRole("button", {name:"Declarations", exact:true}).click();
    await main.locator(".declarations button").filter({hasText:"mermaid.flowchart"}).click();
    assert.equal(await main.locator(".declarations code").textContent(),child.contents);
    assert.equal(await main.locator(".declarations a").last().textContent(),"#core.code");
    await main.getByText("Show in parse tree →").click();
    assert.equal(await editor.evaluate(e => e.value.slice(e.selectionStart,e.selectionEnd)), "flowchart { a[🌿] --> finish }");
    const parse = async (kind, source) => (await page.request.post(url + "/api/parse", {data:{kind,source}})).json();
    const ambiguous = keyword + " f() {\n  flowchart { start --> finish }\n}";
    const conflict = await parse("rust.function", ambiguous);
    assert.deepEqual(conflict.diagnostics[0].candidates, ["demo.chart","mermaid.flowchart"]);
    assert.deepEqual(conflict.declarations, []);
    await editor.fill(ambiguous);
    await main.locator(".diagnostic").click();
    assert.match(await main.locator(".diagnostic").textContent(), /demo.chart, mermaid.flowchart/);
    assert.equal(await editor.evaluate(e=>e.value.slice(e.selectionStart,e.selectionEnd)), "flowchart { start --> finish }");
    const selected = await parse("rust.function", ambiguous.replace("flowchart { start --> finish }",":::{bloom} mermaid.flowchart\n  flowchart { start --> finish }\n  :::"));
    assert.equal(selected.declarations[1].kind, "mermaid.flowchart");
    const same = "flowchart { a[🌿] --> b }";
    const duplicates = keyword+" f() {\n  "+same+"\n\n  "+same+"\n}";
    const repeated = await parse("rust.function", duplicates);
    assert.equal(repeated.construction_error, null);
    assert.deepEqual(repeated.parses.map(p=>p.parent_row),[null,0,0]);
    assert.deepEqual(repeated.parses.slice(1).map(p=>p.start),
      [Buffer.from(duplicates).indexOf(same),Buffer.from(duplicates).lastIndexOf(same)]);
    assert.equal((await parse("rust.function", duplicates.replace("\n\n","\n"))).valid,false);
    const pairSource = keyword+" f() {\n  flowchart { a --> b }\n\n  flowchart { c --> d }\n}";
    const pair = await parse("rust.function", pairSource);
    assert.equal(pair.construction_error, null);
    // The disposable Rust guest returns its buds in reverse syntax order.
    assert.deepEqual(pair.declarations[0].buds, changed ? [3,2] : [2,3]);
    assert.deepEqual(pair.declarations.slice(1).map(d => d.contents),
      (changed ? ["c --> d","a --> b"] : ["a --> b","c --> d"]).map(exported));
    await editor.fill(pairSource);
    await main.locator("output.valid").waitFor();
    await main.getByRole("button", {name:"Declarations", exact:true}).click();
    const buds = main.locator(".declarations button").filter({hasText:"mermaid.flowchart"});
    await buds.first().click();
    assert.equal(await main.locator(".declarations code").textContent(),pair.declarations[1].contents);
    await main.getByText("Show in parse tree →").click();
    assert.equal(await editor.evaluate(e=>e.value.slice(e.selectionStart,e.selectionEnd)),
      changed ? "flowchart { c --> d }" : "flowchart { a --> b }");
    await editor.fill(source);
    await main.locator("output.valid").waitFor();
    const broken = await parse("rust.function", keyword+" f(");
    assert.equal(broken.valid,false);
    assert.deepEqual(broken.declarations,[]);
    const req = await parse("core.spec-requirement","req config {\n    ''Save 🌿.''\n}");
    assert.equal(req.declarations[0].contents,"Save 🌿.");
    assert.equal(req.declarations[0].name,"config");
    assert.deepEqual(api.contexts["core.requirement-body"].used_by, ["core.spec-requirement"]);
    const extended = await parse("core.spec-requirement",
      "req config {\n    ''Save settings.''\n\n    flowchart { a --> b }\n}");
    assert.equal(extended.valid, changed);
    if (changed) {
      assert.equal(extended.construction_error, null);
      const [parent, chart] = extended.declarations;
      assert.equal(parent.contents, "Save settings.");
      assert.deepEqual(parent.buds, [chart.identity]);
      assert.equal(chart.kind, "mermaid.flowchart");
      assert.equal(chart.context, "core.requirement-body");
    } else {
      assert.deepEqual(extended.declarations, []);
    }
    if (changed) {
      // Same text and constructor, different grammar-selected identifier.
      const identical = "struct Example {}";
      const ordinary = await parse("rust.struct", identical);
      const alternate = await parse("rust.flowchart", identical);
      assert.equal(ordinary.declarations[0].name, "Example");
      assert.equal(alternate.declarations[0].name, "struct");
      const nested = await parse("rust.function","fun outer() {\n  flowchart {\n    struct Back { x: T, }\n  }\n}");
      assert.equal(nested.construction_error,null);
      assert.deepEqual(nested.declarations.map(d=>[d.kind,d.name,d.parent,d.context]), [
        ["rust.function","outer",null,null],["mermaid.flowchart",null,1,"core.code"],["rust.struct","Back",2,"rust.code"]
      ]);
      assert.deepEqual(nested.declarations[2].options, [["subject","outer"]]);
      assert.match(nested.declarations[2].contents, /subject=outer/);
      const forged = await parse("rust.function", "fun forge() {\n  flowchart { a --> b }\n}");
      assert.match(forged.construction_error, /Modified or unknown embedding/);
      assert.deepEqual(forged.declarations, []);
      const failed = await parse("rust.function","fun reject() {}");
      assert.equal(failed.valid,true);
      assert.match(failed.construction_error,/guest rejected example/);
      assert.deepEqual(failed.declarations,[]);
    }
    assert.equal(valid, true);
    const chart = nodes.find(n => n.kind === "mermaid.flowchart");
    assert.equal(Buffer.from(source).subarray(chart.start,chart.end).toString(), "flowchart { a[🌿] --> finish }");
    assert.equal(await main.locator(".tree button").count(), nodes.length);
    await main.locator('.tree button[title="finish"].named').last().click();
    assert.equal(await editor.evaluate(e => e.value.slice(e.selectionStart,e.selectionEnd)), "finish");
    await editor.fill(keyword + " load() {");
    await main.locator("output.invalid").waitFor();
    await main.locator(".problem").first().waitFor();
    await editor.fill(source);
    await main.locator("output.valid").waitFor();
    assert.equal(await main.locator(".problem").count(), 0);
    const rule = await main.locator("#rule-function").innerText();
    assert.ok(rule.includes(changed ? '"fun"' : '"fn"'), rule);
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
    if (changed) {
      assert.deepEqual(api.contexts["rust.code"].used_by, ["mermaid.flowchart"]);
      assert.deepEqual(api.contexts["rust.code"].supported_by, ["rust.struct"]);
      await page.getByText("All flora").click();
      await follow("#rust.code");
      await main.getByText("subject · Required — Test option").waitFor();
      await follow("rust.struct");
      await main.locator("#rule-struct").waitFor();
    }
    const shorthand = "functions load, save, reset";
    const expansion = await parse("demo.functions", shorthand);
    assert.equal(expansion.valid, true);
    if (changed) {
      // Only the loaded grammar changed. Generated "fn" is no longer legal.
      assert.match(expansion.construction_error, /Syntax error in generated rust.function/);
      assert.deepEqual(expansion.declarations, []);
    } else {
      const generated = await parse("demo.functions", "functions nested with charts");
      assert.equal(generated.construction_error, null);
      const [, generatedFn, generatedChart] = generated.declarations;
      assert.equal(generatedChart.kind, "mermaid.flowchart");
      assert.equal(generatedChart.generated.source, "flowchart { a --> b }");
      assert.equal(generatedChart.generated.source_id, generatedFn.generated.source_id);
      assert.equal(generatedChart.node, null);
      assert.equal(generatedChart.parent, generatedFn.identity);
      assert.equal(expansion.construction_error, null);
      const [group, ...functions] = expansion.declarations;
      assert.equal(group.generated, null);
      assert.deepEqual(group.buds, [2,3,4]);
      assert.deepEqual(functions.map(f=>f.name), ["load","save","reset"]);
      for (const f of functions) {
        assert.equal(f.parent, group.identity);
        assert.equal(f.kind, "rust.function");
        assert.equal(f.component, f.name);
        assert.equal(f.node, null);
        assert.equal(f.generated.source, "fn "+f.name+"() {}");
        assert.deepEqual(f.generated.nodes, (await parse(f.kind,f.generated.source)).nodes);
      }
      await page.getByText("All flora").click();
      await follow("demo.functions");
      await main.locator("output.valid").waitFor();
      await main.getByRole("button", {name:"Declarations", exact:true}).click();
      await main.getByRole("button", {name:/rust.function save .*Generated/}).click();
      assert.equal(await main.locator(".reveal").count(),0);
      await main.locator(".declarations summary").click();
      const generatedEditor = main.getByLabel("Generated source");
      assert.equal(await generatedEditor.inputValue(), "fn save() {}");
      await main.locator('.declarations .tree button[title="save"]').click();
      assert.equal(await generatedEditor.evaluate(e=>e.value.slice(e.selectionStart,e.selectionEnd)), "save");
      assert.equal(await main.locator("#source").inputValue(), shorthand);
    }
    assert.deepEqual(errors, []);
  } finally {
    server.kill();
    await page.close();
  }
}

function swapName(grammar) {
  grammar.rules.struct.members[0] = {type:"SYMBOL",name:"identifier"};
  grammar.rules.struct.members[1] = {type:"SYMBOL",name:"other"};
  grammar.rules.other = grammar.rules.identifier;
}

function addNestedStruct(grammar) {
  grammar.rules.flowchart.members.splice(3, 0, {type:"SYMBOL",name:"paragraphs[#rust.code]"});
}

async function workspaceInspection(browser) {
  const cwd = mkdtempSync(resolve(".workspace-test-"));
  writeFileSync(join(cwd,"Bloom.toml"), '[flora]\nrust = { path = "../flora/rust" }\nmermaid = { path = "../flora/mermaid" }');
  const source = "req config {\r\n    ''Save 🌿.''\r\n}\r\n\r\nfn load() {\r\n    flowchart { start --> finish }\r\n}";
  writeFileSync(join(cwd,"spec.bloom"),source);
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
    await main.getByRole("heading",{name:"Declarations"}).waitFor();
    assert.equal(await main.locator(".roots > div").count(),2);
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
    await main.locator(".tree .active").waitFor();
    assert.equal(await main.locator(".line-numbers").textContent(),"1\n2\n3\n4\n5\n6\n7");
    const viewport = main.locator(".file-source");
    assert.equal(await viewport.evaluate(el=>el.scrollTop / parseFloat(getComputedStyle(el).lineHeight)),4);
    await viewport.evaluate(el=>el.scrollTop=0);
    assert.equal(await viewport.evaluate(el=>el.scrollTop),0);
    await main.getByRole("button",{name:"Declarations",exact:true}).click();
    await main.getByRole("button",{name:/mermaid.flowchart/}).click();
    await main.getByText("Show in parse tree",{exact:false}).click();
    assert.equal(await text.evaluate(t=>t.value.slice(t.selectionStart,t.selectionEnd)),"flowchart { start --> finish }");
    await main.getByRole("link",{name:"rust.function",exact:true}).click();
    await main.getByRole("heading",{name:"Grammar",exact:true}).waitFor();
    await main.getByText("View instances").click();
    await main.getByRole("link",{name:"load",exact:true}).waitFor();
    assert.equal(await main.locator(".roots > div").count(),1);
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
    for (const dir of ["wit", "flora/tree", "flora/sdk", "flora/rust", "flora/mermaid"]) cpSync(dir, join(temp,dir), {recursive:true});
    writeFileSync(join(temp,"Cargo.toml"), '[workspace]\nmembers=["flora/*"]\nresolver="3"\n');
    cpSync("Cargo.lock",join(temp,"Cargo.lock"));
    const edit = (name, transform) => {
      const path = join(temp,"flora/rust/src",name);
      const old = read(path), next = transform(old);
      assert.notEqual(old, next);
      writeFileSync(path, next);
    };
    const alt = JSON.parse(read("flora/rust/src/struct.json"));
    swapName(alt);
    writeFileSync(join(temp,"flora/rust/src/alternate.json"), JSON.stringify(alt));
    edit("function.json", s => s.replace('"fn"', '"fun"'));
    edit("lib.rs", s => s.replace("kinds: &[", 'kinds: &[Definition { name:"flowchart", supports:&[], construct:rust_item, grammar:include_str!("alternate.json") },').replace("contexts: vec![]", `contexts: vec![Context {
      name:"code".into(), options:vec![ContextOption {
        name:"subject".into(), required:true, description:"Test option".into()
      }]
    }]`).replace(/(name: "struct",\s*supports: )&\[\("core", "top-level"\)\]/, '$1&[("core","top-level"),("rust","code")]'));
    edit("lib.rs", s => s.replace("Ok(Instance {", 'children.reverse(); if name == "reject" {return Err("guest rejected example".into())} Ok(Instance {'));
    edit("lib.rs", s => s.replace("for embedded in input.embedded() {", `
      if let Some(option) = input.options.first() {
        contents.push_str(&format!(" {}={}", option.key.text, option.value.text));
      }
      let cloned=parent.clone();
      if cloned!=parent || cloned.hash()!=parent.hash() {return Err("Identity clone changed".into())}
      if let ParseOrigin::Absolute(loc)=input.handle.span().origin {
          if loc.label()!="editor" {return Err("Expected editor".into())}
      }
      if input.handle.embedded_node(&input.nodes[0]).is_ok(){return Err("Root became an embedding".into())}
      if input.handle.subtree_from_path(&[1]).is_ok() { return Err("Identifier became a parse tree".into()); }
      for embedded in input.embedded() {
        if name == "forge" {
          let mut forged=embedded.clone();
          forged.end+=1;
          input.handle.embedded_node(&forged)?;
        }
        let path=input.handle.subtree_from_path(&[3,1])?;
        if path.grammar().json()!=bloom.grammar_for(&VocabularyKind::qualified("mermaid.flowchart")?)?.json() {
            return Err("Incorrect embedding grammar".into());
        }
        let span=input.handle.embedded_node(embedded)?.span();
        let ParseOrigin::Parent(origin)=span.origin else {return Err("Expected relative origin".into())};
        if origin.json()!=input.handle.json() || span.start as usize!=embedded.input_range().start || span.end as usize!=embedded.input_range().end {
            return Err("Incorrect origin".into());
        }
    `));
    const mermaid = join(temp,"flora/mermaid/src");
    const grammar = JSON.parse(read(join(mermaid,"flowchart.json")));
    addNestedStruct(grammar);
    writeFileSync(join(mermaid,"flowchart.json"), JSON.stringify(grammar));
    const guest = join(mermaid,"lib.rs");
    writeFileSync(guest,read(guest).replace("_: &BloomContext", "bloom: &BloomContext")
      .replace('("core", "code")', '("core", "code"), ("core", "requirement-body")')
      .replace("contents: statements,", 'contents: format!("Guest: {statements}"),')
      .replace("Ok(Instance {", "let parent = ids.fresh(None)?; Ok(Instance {")
      .replace("identity: ids.fresh(None)?", "identity: parent.clone()")
      .replace("children: Buds::default()", 'children: input.embedded().map(|c|bloom.instantiate_embedded(&parent, &input.handle.embedded_node(c)?,c, &[LinkOption::new("subject","outer")])).collect::<Result<Vec<_>,_>>()?.into()'));
    execFileSync("cargo", ["build","--offline","--target","wasm32-wasip2","-p","bloom-rust","-p","bloom-mermaid"],
      { cwd:temp, env:{...process.env,CARGO_TARGET_DIR:join(temp,"target")}, stdio:"inherit" });
    await inspect(browser, [join(wasm(join(temp,"target")),"bloom_rust.wasm"),
      join(wasm(join(temp,"target")),"bloom_mermaid.wasm"), component("core"),component("demo")], true);
    console.log("Vocabulary, browser navigation and component replacement passed.");
  } finally {
    await browser.close();
    rmSync(temp, {recursive:true,force:true});
  }
}
test().catch(error => { console.error(error); process.exitCode = 1; });
