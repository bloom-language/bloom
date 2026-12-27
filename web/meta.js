import { example } from "/example.js";
const main = document.querySelector("main");
const nav = document.querySelector("nav");
const escape = s => String(s).replaceAll("&", "&amp;").replaceAll("<", "&lt;")
  .replaceAll(">", "&gt;").replaceAll('"', "&quot;");
const keys = Object.keys;
let catalog;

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

function render() {
  const [, type, key, rule] = location.hash.split("/").map(decodeURIComponent);
  const { flora, kinds, contexts } = catalog;
  const owned = (items, owner) => keys(items).filter(id => id.startsWith(owner + "."));
  nav.innerHTML = '<a class="home" href="#/">All flora</a>' + flora.map(owner =>
    `<div class="owner">${link("flora", owner)}</div>` +
    owned(kinds,owner).map(id => link("kind", id, id.slice(owner.length+1))).join("") +
    owned(contexts,owner).filter(id => !contexts[id].implicit).map(id => link("context", id)).join("")
  ).join("");
  const heading = (category, title) =>
    `<div class="eyebrow">${category}</div><h1>${escape(title)}</h1>`;
  const parent = key && link("flora", key.split(".")[0]);
  if (!type || type === "flora" && flora.includes(key)) {
    const owners = type ? [key] : flora;
    main.innerHTML = heading(type ? "Flora" : "Workspace", type ? key : "Loaded flora") +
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
    main.querySelector(".grammar").before(example(key));
    const buttons = main.querySelectorAll(".grammar .switch button");
    buttons.forEach((button,index) => button.onclick = () => {
      buttons.forEach(b => b.setAttribute("aria-pressed", b === button));
      main.querySelector(".rules").hidden = index === 1;
      main.querySelector("pre").hidden = index === 0;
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
  window.addEventListener("hashchange", render);
  render();
} catch (error) {
  main.textContent = "Could not open vocabulary: " + error.message;
}
