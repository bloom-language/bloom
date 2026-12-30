import { example, selectorText } from "/example.js";
const main = document.querySelector("main");
const nav = document.querySelector("nav");
const escape = s => String(s).replaceAll("&", "&amp;").replaceAll("<", "&lt;")
  .replaceAll(">", "&gt;").replaceAll('"', "&quot;");
const keys = Object.keys;
let catalog, workspace;

// Every label originating in a guest is text, including regexes and rule names.
function link(type, id, label = type === "context" ? "#" + id : id) {
  const href = "#/" + type + "/" + encodeURIComponent(id);
  const current = location.hash === href ? ' aria-current="page"' : "";
  return `<a href="${href}"${current}>${escape(label)}</a>`;
}

function expression(node, kind) {
  const inner = () => expression(node.content, kind);
  const group = () => ["CHOICE", "SEQ"].includes(node.content.type)
    ? "(" + inner() + ")" : inner();
  switch (node.type) {
    case "SYMBOL": {
      const match = /^paragraphs\[#(.+)\]$/.exec(node.name);
      if (match) return "paragraphs[" + link("context", match[1]) + "]";
      return `<a href="#/kind/${encodeURIComponent(kind)}/${encodeURIComponent(node.name)}">${escape(node.name)}</a>`;
    }
    case "STRING": return '<b>' + escape(JSON.stringify(node.value)) + '</b>';
    case "PATTERN": return '<i>/' + escape(node.value) + '/</i>';
    case "SEQ": return node.members.map(m => m.type === "CHOICE"
      ? "(" + expression(m, kind) + ")" : expression(m, kind)).join(" ");
    case "CHOICE": return node.members.map(m => expression(m, kind)).join(" | ");
    case "BLANK": return "ε";
    case "REPEAT": return group() + "*";
    case "REPEAT1": return group() + "+";
    case "FIELD": return escape(node.name) + ": " + group();
    default: return escape(JSON.stringify(node));
  }
}

function grammar(id, value) {
  if (!value) return '<section class="grammar"><div class="bar"><h2>Grammar</h2> No grammar supplied</div></section>';
  const rules = Object.entries(value.rules).map(([name, node]) =>
    `<div class="rule" id="rule-${escape(name)}"><strong>${escape(name)}</strong>
      <span> ::= </span><code>${expression(node, id)}</code></div>`).join("");
  return `<section class="grammar"><div class="bar"><h2>Grammar</h2>
    <div class="switch"><button aria-pressed="true">Rules</button><button aria-pressed="false">Raw JSON</button></div></div>
    <div class="rules">${rules}</div><pre hidden>${escape(JSON.stringify(value, null, 2))}</pre></section>`;
}

function list(title, type, ids) {
  return `<section><h2>${title}</h2><div class="links">${ids.map(id => link(type, id)).join("") || "None"}</div></section>`;
}

function roots(selectedKind, container = main) {
  const kindLink = id => id === "error" ? "Error" : link("kind", id);
  const { declarations, roots, diagnostics } = workspace;
  container.innerHTML = `${container === main ? '<div class="eyebrow">Workspace</div><h1>Declarations</h1>' : link("workspace","","All declarations")}
    <div class="filters">
      <input type="search" aria-label="Search declarations" placeholder="Search names and files">
      <select aria-label="Flora"><option value="">All flora</option></select>
      <select aria-label="Source file"><option value="">All files</option></select>
      <select aria-label="Declaration kind"><option value="">All kinds</option></select>
      <a href="/api/workspace" class="api">Workspace JSON ↗</a>
    </div>
    ${diagnostics.map(d => `<p class="invalid">${escape(d.file)}:${d.line} · ${escape(d.message)}</p>`).join("")}
    <div class="roots"></div>`;
  const input = container.querySelector("input");
  const [flora, file, select] = container.querySelectorAll("select");
  for (const id of catalog.flora) flora.add(new Option(id,id));
  for (const path of new Set(roots.map(r=>r.file))) file.add(new Option(path,path));
  for (const kind of keys(catalog.kinds)) {
    select.add(new Option(kind, kind));
  }
  if (selectedKind && Object.hasOwn(catalog.kinds, selectedKind)) select.value = selectedKind;
  function filter() {
    container.querySelector(".roots").innerHTML = roots.map((root, index) => {
      const { name, kind } = declarations[root.first];
      if (flora.value && kind.split(".")[0] !== flora.value) return "";
      if (file.value && root.file !== file.value) return "";
      if (select.value && select.value !== kind) return "";
      if (!(root.file + " " + (name ?? "")).toLowerCase().includes(input.value.toLowerCase())) return "";
      return `<div>${link("declaration", index, name ?? "Anonymous")}
        ${kindLink(kind)}<small>${escape(root.file)}:${root.line}</small></div>`;
    }).join("") || "<p>No matching declarations.</p>";
  }
  input.oninput = flora.onchange = file.onchange = select.onchange = filter;
  filter();
}

function outlines(provider) {
  const paths = keys(workspace.outlines).filter(path => !provider || workspace.outlines[path].items[0]?.provider === provider);
  main.innerHTML = '<div class="eyebrow">Workspace</div><h1>' + escape(provider || "Outlines") + '</h1>' +
    '<div class="outline-files">' + (paths.map(path => {
      const {items,error} = workspace.outlines[path];
      return `<a href="#/outline/${encodeURIComponent(path)}/0"><strong>${escape(path)}</strong>
        <span>${error ? "Unavailable" : escape(items[0].provider)}</span>
        <small>${error ? "!" : items.length-1 + " items"}</small></a>`;
    }).join("") || "No files matched the loaded outline providers.") + '</div>' +
    '<section><h2>Outline providers</h2>' + keys(catalog.outline_providers).map(key =>
      `<p>${link("flora",key.split(".")[0],key)} · ${catalog.outline_providers[key].map(ext=>"."+escape(ext)).join(", ") || "Explicit only"}</p>`
    ).join("") + '</section>';
}

function fileTree(active, warning) {
  const tree = new Map();
  function folder(parts) {
    let dir = tree;
    for (const part of parts) {
      if (!dir.has(part)) dir.set(part, new Map());
      dir = dir.get(part);
    }
    return dir;
  }
  for (const path of workspace.directories) folder(path.split("/"));
  for (const path of keys(workspace.files)) {
    const parts = path.split("/");
    const file = parts.pop();
    folder(parts).set(file, path);
  }
  const current = path => path === active ? 'aria-current="page"' : "";
  function show(dir, prefix) {
    return [...dir].map(([name,value]) => {
      const path = prefix + name;
      return value instanceof Map
        ? `<details open><summary><a href="#/directory/${encodeURIComponent(path)}" ${current(path)}>${escape(name)}</a></summary>${show(value,path+"/")}</details>`
        : `<a href="#/outline/${encodeURIComponent(path)}/0" title="${escape(path)}" ${current(path)}>${escape(name)}</a>`;
    }).join("");
  }
  return `${warning ? `<p class="invalid" role="alert">${escape(warning)}</p>` : ""}
    <div class="files"><a href="#/directory/%2F" ${current("/")}>/</a>${show(tree,"")}</div>
    <a class="api" href="/api/workspace">Workspace JSON ↗</a>`;
}

function sidebar(mode, path, warning) {
  const { flora, kinds, contexts } = catalog;
  const project = () => '<a class="home" href="#/flora">All flora</a>' + flora.map(owner =>
    `<div class="owner">${link("flora", owner)}</div>` +
    owned(kinds,owner).map(id => link("kind", id, id.slice(owner.length+1))).join("") +
    owned(contexts,owner).filter(id => !contexts[id].implicit).map(id => link("context", id)).join("")
  ).join("");
  if (!workspace) {
    nav.innerHTML = project();
    return;
  }
  nav.className = "browser-nav";
  nav.innerHTML = `<div class="switch">${["Workspace","Declarations","Project"].map(label =>
    `<button aria-pressed="${mode===label}">${label}</button>`).join("")}</div><div class="panel"></div>`;
  const panel = nav.querySelector(".panel");
  for (const button of nav.querySelectorAll("button")) {
    button.onclick = () => sidebar(button.textContent, path, warning);
  }
  if (mode === "Workspace") panel.innerHTML = fileTree(path, warning);
  if (mode === "Declarations") roots(null,panel);
  if (mode === "Project") panel.innerHTML = project() + '<a class="home" href="#/outlines">Outline providers</a>';
  panel.querySelector("[aria-current]")?.scrollIntoView({block:"nearest"});
}

function outline(path, selection) {
  const {items=[],error} = workspace.outlines[path] ?? {};
  const index = Number(selection || 0);
  const item = items[index];
  const source = workspace.files[path];
  const rows = items.map((n,i) => {
    const title = n.name?.join("::") || (i===0 ? path.split("/").pop() : "");
    const ordinal = n.selector.at(-1)?.ordinal;
    return `<a href="#/outline/${encodeURIComponent(path)}/${i}" style="padding-left:${10+14*n.selector.length}px"
      ${i===index ? 'aria-current="page"' : ""}><span>${escape(n.kind)}</span>
      ${escape(title)}${n.diagnostics.length ? '<b class="invalid">!</b>' : ""}${ordinal ? " #"+ordinal : ""}<small>${n.line}</small></a>`;
  }).join("");
  const declarations = workspace.roots.flatMap((root,i) => {
    if (root.file !== path || (item && root.owner !== index)) return [];
    const decl = workspace.declarations[root.first];
    return [link("declaration",i,`${decl.name ?? decl.kind} · line ${root.line}`)];
  }).join("");
  const regions = [];
  if (item) {
    regions.push({title:"Whole item",range:item});
    if (item.name_span) regions.push({title:"Name",range:item.name_span});
    for (const a of item.attachments) regions.push({title:a.kind.replaceAll("-", " "),range:a.range});
    for (const d of item.diagnostics) regions.push({title:d.level+" · "+d.message,range:d.range,level:d.level});
  }
  const bytes = new TextEncoder().encode(source);
  const decode = new TextDecoder("utf-8",{ignoreBOM:true});
  const slice = (a,b) => escape(decode.decode(bytes.subarray(a,b)));
  function selectRegion(selected) {
    // All inspection ranges are absolute UTF-8 byte offsets, including embedded items.
    let html = escape(source);
    if (item && (index !== 0 || selected !== 0)) {
      const {start,end} = regions[selected].range;
      const marked = slice(start,end).split("\n").map(line=>"<mark>"+line+"</mark>").join("\n");
      html = slice(0,start)+marked+slice(end);
    }
    const pre=main.querySelector(".outline-source");
    pre.innerHTML=html.split("\n").map((line,i)=>'<small>'+(i+1)+'</small>'+line).join("\n");
    pre.querySelector("mark")?.scrollIntoView({block:"center",inline:"nearest"});
    main.querySelectorAll(".regions button").forEach((button,i)=>button.setAttribute("aria-pressed",i===selected));
  }
  main.className="reading";
  main.innerHTML = `<div class="outline-view">
    <div><div class="bar"><h1>${escape(path)}</h1><small>${escape(item?.provider ?? "")}</small></div>
      <pre class="outline-source"></pre></div>
    <div><div class="bar"><h2>Outline</h2><small>Line</small></div>
      ${error || (!item && index) ? `<p class="invalid">${escape(error || "Unknown outline item")}</p>` : ""}
      <div class="outline-items">${rows || declarations || "No outline available"}</div>
      ${item ? `<div class="outline-meta"><h2>Selector</h2><code>${escape(selectorText(item.selector)||"File root")}</code>
        ${declarations ? `<div class="section-declarations"><h2>Declarations</h2>${declarations}</div>` : ""}
        ${regions.length>1 ? `<div class="regions"><h2>Source ranges</h2>${regions.map(r =>
          `<button class="${r.level==="error"?"invalid":""}">${escape(r.title)} <small>${r.range.start}–${r.range.end}</small></button>`).join("")}</div>` : ""}
        <details><summary>Hashes and source range</summary>
          ${item.fingerprints ? `<p>Scheme</p><code>${escape(item.fingerprints.scheme)}</code>
            <p>Own</p><code>${escape(item.fingerprints.own)}</code>
            <p>Structural</p><code>${escape(item.fingerprints.structural)}</code>` : ""}
          <p>Identity</p><code>${item.identity_hash}</code>
          <p>Content</p><code>${item.content_hash}</code>
          <p>UTF-8 bytes</p><code>${item.start}–${item.end}</code>
        </details></div>` : ""}
    </div></div>`;
  main.querySelector(".outline-items [aria-current]")?.scrollIntoView({block:"nearest"});
  main.querySelectorAll(".regions button").forEach((button,i)=>button.onclick=()=>selectRegion(i));
  selectRegion(0);
}

const owned = (items, owner) => keys(items).filter(id => id.startsWith(owner + "."));

function render() {
  let [, type, key, rule] = location.hash.split("/").map(decodeURIComponent);
  const { flora, kinds, contexts } = catalog;
  const start = workspace?.start_page;
  main.className = "";
  let warning;
  if (workspace && !type) {
    type = start.target == null ? "directory" : "outline";
    key = start.error ? "/" : start.path;
    rule = start.target;
    if (start.error) warning = "Cannot open " + start.address + " · " + start.error;
  }
  const browsing = type === "directory" || type === "outline";
  const mode = browsing ? "Workspace"
    : ["workspace","declaration"].includes(type) ? "Declarations" : "Project";
  sidebar(mode,browsing ? key : workspace?.roots[key]?.file,warning);
  const heading = (category, title) =>
    `<div class="eyebrow">${category}</div><h1>${escape(title)}</h1>`;
  const parent = key && link("flora", key.split(".")[0]);
  if (workspace && type === "outlines") {
    outlines(key);
  } else if (workspace && type === "outline" && Object.hasOwn(workspace.files,key)) {
    outline(key,rule);
  } else if (workspace && type === "directory") {
    main.replaceChildren();
  } else if (workspace && type === "workspace") {
    roots(key);
  } else if (workspace && type === "declaration" && /^\d+$/.test(key) && workspace.roots[key]) {
    const root = workspace.roots[key];
    const items = workspace.declarations.slice(root.first, root.first + root.count);
    const { kind, name } = items[0];
    main.innerHTML = heading(link("workspace","","Declarations") + " / " + (kind === "error" ? "Error" : link("kind",kind)), name ?? "Anonymous");
    if (root.owner != null) {
      const owner = workspace.outlines[root.file].items[root.owner];
      const back = document.createElement("a");
      back.href = "#/outline/" + encodeURIComponent(root.file) + "/" + root.owner;
      back.textContent = "In " + (owner.name?.join("::") || root.file);
      main.append(back);
    }
    main.append(example(kind, {...root, items, text:workspace.files[root.file]}));
  } else if (!type || type === "flora" && (!key || flora.includes(key))) {
    const owners = key ? [key] : flora;
    main.innerHTML = heading(key ? "Flora" : "Workspace", key || "Loaded flora") +
      owners.map(owner => `<article><h2>${link("flora",owner)} <small>↗</small></h2>
        ${list("Declaration kinds","kind",owned(kinds,owner))}
        ${list("Contexts","context",owned(contexts,owner).filter(id => !contexts[id].implicit))}
        ${owned(catalog.outline_providers,owner).length ? `<section><h2>Outline providers</h2><div>${owned(catalog.outline_providers,owner).map(id=>link("outlines",id)).join(" ")}</div></section>` : ""}
        <details><summary>Implicit contexts</summary>
          ${list("One per kind","context",owned(kinds,owner))}</details></article>`).join("");
  } else if (type === "kind" && Object.hasOwn(kinds,key)) {
    const kind = kinds[key];
    main.innerHTML = heading(parent+" / Declaration kind", key) +
      grammar(key,kind.grammar) +
      list("Contexts used by this grammar","context",kind.uses) +
      list("Supported contexts","context",kind.supports);
    if (workspace) main.querySelector("h1").insertAdjacentHTML("afterend", link("workspace",key,"View instances"));
    main.querySelector(".grammar").before(example(key));
    const buttons = main.querySelectorAll(".grammar .switch button");
    buttons.forEach((button,index) => button.onclick = () => {
      buttons.forEach(b => b.setAttribute("aria-pressed", b === button));
      main.querySelector(".rules").hidden = index === 1;
      main.querySelector(".grammar pre").hidden = index === 0;
    });
    if (rule) {
      const selected = document.getElementById("rule-"+rule);
      selected?.classList.add("selected");
      selected?.scrollIntoView({block:"nearest"});
    }
  } else if (type === "context" && Object.hasOwn(contexts,key)) {
    const ctx = contexts[key];
    main.innerHTML = heading(parent + (ctx.implicit ? " / Implicit context" : " / Context"), "#"+key) +
      list("Supporting kinds","kind",ctx.supported_by) +
      list("Grammars using this context","kind",ctx.used_by) +
      '<section><h2>Options</h2>' + (ctx.options.map(o =>
        `<p><code>${escape(o.name)}</code> · ${o.required ? "Required" : "Optional"} — ${escape(o.description)}</p>`
      ).join("") || "None") + "</section>";
  } else {
    main.innerHTML = 'Unknown vocabulary entry. <a href="#/">Browse all flora</a>';
  }
  document.title = (main.querySelector("h1")?.textContent || "Meta") + " · Bloom";
  if (!rule || type === "outline") window.scrollTo(0,0);
}

try {
  const response = await fetch("/api/vocabulary");
  if (!response.ok) throw new Error(response.statusText);
  catalog = await response.json();
  workspace = await (await fetch("/api/workspace")).json();

  window.addEventListener("hashchange", render);
  render();
} catch (error) {
  main.textContent = "Could not open vocabulary: " + error.message;
}
