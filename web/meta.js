import { example } from "/example.js";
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

function roots(selectedKind) {
  const kindLink = id => id === "error" ? "Error" : link("kind", id);
  const { declarations, roots, diagnostics } = workspace;
  main.innerHTML = `<div class="eyebrow">Workspace</div><h1>Declarations</h1>
    <div class="filters">
      <input type="search" aria-label="Search declarations" placeholder="Search names and files">
      <select aria-label="Flora"><option value="">All flora</option></select>
      <select aria-label="Source file"><option value="">All files</option></select>
      <select aria-label="Declaration kind"><option value="">All kinds</option></select>
      <a href="/api/workspace" class="api">Workspace JSON ↗</a>
    </div>
    ${diagnostics.map(d => `<p class="invalid">${escape(d.file)}:${d.line} · ${escape(d.message)}</p>`).join("")}
    <div class="roots"></div>`;
  const input = main.querySelector("input");
  const [flora, file, select] = main.querySelectorAll("select");
  for (const id of catalog.flora) flora.add(new Option(id,id));
  for (const path of keys(workspace.files)) file.add(new Option(path,path));
  for (const kind of keys(catalog.kinds)) {
    select.add(new Option(kind, kind));
  }
  if (selectedKind && Object.hasOwn(catalog.kinds, selectedKind)) select.value = selectedKind;
  function filter() {
    main.querySelector(".roots").innerHTML = roots.map((root, index) => {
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

function render() {
  const [, type, key, rule] = location.hash.split("/").map(decodeURIComponent);
  const { flora, kinds, contexts } = catalog;
  const owned = (items, owner) => keys(items).filter(id => id.startsWith(owner + "."));
  nav.innerHTML = '<a class="home" href="#/">All flora</a>' + flora.map(owner =>
    `<div class="owner">${link("flora", owner)}</div>` +
    owned(kinds,owner).map(id => link("kind", id, id.slice(owner.length+1))).join("") +
    owned(contexts,owner).filter(id => !contexts[id].implicit).map(id => link("context", id)).join("")
  ).join("");
  if (workspace) nav.querySelector(".home").href = "#/flora";
  if (workspace) nav.insertAdjacentHTML("afterbegin", '<a class="home" href="#/workspace">Declarations</a>');
  const heading = (category, title) =>
    `<div class="eyebrow">${category}</div><h1>${escape(title)}</h1>`;
  const parent = key && link("flora", key.split(".")[0]);
  if (workspace && (!type || type === "workspace")) {
    roots(key);
  } else if (workspace && type === "declaration" && /^\d+$/.test(key) && workspace.roots[key]) {
    const root = workspace.roots[key];
    const items = workspace.declarations.slice(root.first, root.first + root.count);
    const { kind, name } = items[0];
    main.innerHTML = heading(link("workspace","","Declarations") + " / " + (kind === "error" ? "Error" : link("kind",kind)), name ?? "Anonymous");
    main.append(example(kind, {...root, items, text:workspace.files[root.file]}));
  } else if (!type || type === "flora" && (!key || flora.includes(key))) {
    const owners = key ? [key] : flora;
    main.innerHTML = heading(key ? "Flora" : "Workspace", key || "Loaded flora") +
      owners.map(owner => `<article><h2>${link("flora",owner)} <small>↗</small></h2>
        ${list("Declaration kinds","kind",owned(kinds,owner))}
        ${list("Contexts","context",owned(contexts,owner).filter(id => !contexts[id].implicit))}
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
  if (!rule) window.scrollTo(0,0);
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
