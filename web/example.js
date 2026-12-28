const samples = {
  "demo.chart": "flowchart { start --> finish }",
  "demo.functions": "functions load, save, reset",
  "core.spec-requirement": "req config {\n    ''Store the configuration.''\n}",
  "rust.function": "fn load() -> Config {\n    flowchart {\n        start --> done\n    }\n}",
  "rust.struct": "struct Point {\n    x: i32,\n    y: i32,\n}",
  "mermaid.flowchart": "flowchart {\n    a[Start] --> b[Finish]\n}",
  "mermaid.sequence-diagram": "sequenceDiagram {\n    Alice ->> Bob: Hello\n}",
};
const drafts = new Map();

export function example(kind, snapshot) {
  const panel = document.createElement("section");
  panel.className = "example";
  panel.innerHTML = `
    <div class="editor">
      <div class="bar"><label for="source">Try an example</label><button>Reset</button></div>
      <textarea id="source" placeholder="Type a declaration…" spellcheck="false"
        autocapitalize="off" autocomplete="off"></textarea>
    </div>
    <div class="result">
      <div class="bar">
        <div class="switch" aria-label="Example view">
          <button aria-pressed="true">Parse tree</button>
          <button aria-pressed="false">Declarations</button>
        </div>
        <output aria-live="polite"></output>
      </div>
      <div class="tree"></div>
      <div class="declarations" hidden></div>
    </div>`;
  const source = panel.querySelector("textarea");
  const status = panel.querySelector("output");
  const tree = panel.querySelector(".tree");
  const declarations = panel.querySelector(".declarations");
  const tabs = panel.querySelectorAll(".switch button");
  function showDeclarations(active) {
    tabs.forEach((button, index) => button.setAttribute("aria-pressed", active === (index === 1)));
    tree.hidden = active;
    declarations.hidden = !active;
  }
  tabs[0].onclick = () => showDeclarations(false);
  tabs[1].onclick = () => showDeclarations(true);
  if (snapshot) {
    const { file, text, start, line, parse, items } = snapshot;
    panel.querySelector("label").textContent = file + ":" + line;
    panel.querySelector(".editor button").remove();
    source.readOnly = true;
    source.value = text;
    const revealLine = numberedSource(source, line);
    showTree(tree, source, parse.nodes, [], text, start, revealLine);
    showHierarchy(declarations, items, index => {
      showDeclarations(false);
      tree.children[index].click();
      tree.children[index].scrollIntoView({block:"nearest"});
    });
    // The panel has no layout until Meta attaches it to the document.
    requestAnimationFrame(() => {
      if (panel.isConnected) tree.firstChild?.click();
    });
    return panel;
  }
  const sample = samples[kind] ?? "";
  source.value = drafts.get(kind) ?? sample;

  let timer, pending;
  function edit() {
    clearTimeout(timer);
    pending?.abort();
    const text = source.value;
    drafts.set(kind, text);
    tree.replaceChildren();
    declarations.replaceChildren();
    status.className = "";
    status.textContent = text ? "Parsing…" : "Waiting for input";
    if (!text) return;
    const controller = new AbortController();
    pending = controller;
    timer = setTimeout(async () => {
      if (!panel.isConnected) return;
      try {
        const response = await fetch("/api/parse", {
          method: "POST", headers: {"Content-Type": "application/json"},
          body: JSON.stringify({kind, source:text}), signal:controller.signal,
        });
        if (!response.ok) throw new Error(await response.text());
        const result = await response.json();
        if (controller.signal.aborted) return;
        status.className = result.valid ? "valid" : "invalid";
        status.textContent = result.valid ? "Parsed" : "Syntax error";
        showTree(tree, source, result.nodes, result.diagnostics);
        if (result.diagnostics.length) {
          status.textContent = result.diagnostics.some(d => d.candidates.length) ? "Ambiguous" : "No match";
        }
        if (result.construction_error) {
          status.className = "invalid";
          status.textContent = "Build failed";
          declarations.textContent = result.construction_error;
        } else if (!result.valid) {
          declarations.textContent = result.diagnostics.map(d => d.message).join("\n") ||
            "Fix the syntax errors in the parse tree to construct declarations.";
        } else {
          showHierarchy(declarations, result.declarations, index => {
            showDeclarations(false);
            const row = tree.children[index];
            row.click();
            row.scrollIntoView({block:"nearest"});
          });
        }
      } catch (error) {
        if (controller.signal.aborted) return;
        status.textContent = "Unavailable";
        status.className = "invalid";
        tree.textContent = declarations.textContent = error.message;
      }
    }, 200);
  }
  source.oninput = edit;
  panel.querySelector("button").onclick = () => {
    source.value = sample;
    edit();
    source.focus();
  };
  edit();
  return panel;
}

function numberedSource(source, line) {
  const viewport = document.createElement("div");
  viewport.className = "file-source";
  const gutter = document.createElement("div");
  gutter.className = "line-numbers";
  gutter.setAttribute("aria-hidden", "true");
  const lines = source.value.split("\n");
  gutter.textContent = lines.map((_, i) => i + 1).join("\n");
  source.wrap = "off";
  source.style.height = lines.length + "lh";
  source.replaceWith(viewport);
  viewport.append(gutter, source);

  let initial = true;
  return from => {
    const row = initial ? line - 1 : source.value.slice(0, from).split("\n").length - 1;
    const height = parseFloat(getComputedStyle(source).lineHeight);
    const top = row * height;
    if (initial || top < viewport.scrollTop || top + height > viewport.scrollTop + viewport.clientHeight) {
      viewport.scrollTop = top;
    }
    initial = false;
  };
}

function showTree(tree, source, nodes, diagnostics = [], text = source.value, base = 0, revealLine) {
  // Tree-sitter uses UTF-8 bytes. Textarea selections count UTF-16 code units.
  const offsets = [0];
  let bytes = 0, units = 0;
  let previous;
  for (const char of text) {
    const cp = char.codePointAt(0);
    bytes += cp < 128 ? 1 : cp < 2048 ? 2 : cp < 65536 ? 3 : 4;
    // Textareas normalize CRLF to one code unit.
    if (previous !== "\r" || char !== "\n") units += char.length;
    previous = char;
    offsets[bytes] = units;
  }
  const fragment = document.createDocumentFragment();
  for (const node of nodes) {
    const row = document.createElement("button");
    row.className = node.error || node.missing ? "problem" : node.named ? "named" : "token";
    row.style.paddingLeft = (8 + 14 * node.depth) + "px";
    const from = offsets[base + node.start], to = offsets[base + node.end];
    const label = node.named ? node.kind : JSON.stringify(node.kind);
    row.textContent = (node.missing ? "Missing " : "") + (node.field ? node.field + ": " : "") + label;
    const diagnostic = node.context && diagnostics.find(d => d.start === node.start && d.end === node.end);
    if (diagnostic) {
      row.className = "problem diagnostic";
      row.textContent = diagnostic.message;
    } else if (node.target) {
      row.textContent += " → " + node.target;
    }
    const span = document.createElement("small");
    span.textContent = node.start + "–" + node.end;
    span.title = "UTF-8 byte range, end exclusive";
    row.append(span);
    row.title = source.value.slice(from, Math.min(from + 100, to));
    row.onclick = () => {
      tree.querySelector(".active")?.classList.remove("active");
      row.classList.add("active");
      source.focus({preventScroll:true});
      source.setSelectionRange(from, to);
      revealLine?.(from);
    };
    fragment.append(row);
  }
  tree.append(fragment);
  const error = tree.querySelector(".problem");
  tree.scrollTop = error ? error.offsetTop - 48 : 0;
}

function showHierarchy(container, items, reveal) {
  const rows = document.createElement("div");
  const detail = document.createElement("div");
  const depths = new Map();
  container.append(rows, detail);
  for (const item of items) {
    const row = document.createElement("button");
    const depth = item.parent === null ? 0 : depths.get(item.parent) + 1;
    depths.set(item.identity, depth);
    row.style.paddingLeft = (8 + 14 * depth) + "px";
    row.textContent = (depth ? "↳ " : "") + item.kind + (item.name ? " " + item.name : "") + "  #" + item.identity;
    if (item.generated) row.textContent += " · Generated";
    rows.append(row);
    row.onclick = () => {
      rows.querySelector(".active")?.classList.remove("active");
      row.classList.add("active");
      detail.innerHTML = `<dl></dl><button class="reveal">Show in parse tree →</button>
        <h3>Contents</h3><code></code>`;
      const fields = detail.querySelector("dl");
      for (const [label, value] of [
        ["Origin", item.generated ? "Generated" : "Authored"],
        ...(item.component ? [["Address", item.component]] : []),
        ...item.options.map(([key, value]) => ["#" + key, value]),
        ["Identity", "#" + item.identity],
        ["Name", item.name ?? "Anonymous"],
        ["Kind", item.kind],
        ["Parent", item.parent === null ? "Root" : "#" + item.parent],
        ["Context", item.context ? "#" + item.context : "None"],
        ["Buds", item.buds.map(id => "#" + id).join(", ") || "None"],
      ]) {
        const term = document.createElement("dt");
        term.textContent = label;
        const description = document.createElement("dd");
        if (label === "Kind" || (label === "Context" && item.context)) {
          const link = document.createElement("a");
          link.href = "#/" + label.toLowerCase() + "/" + encodeURIComponent(label === "Kind" ? item.kind : item.context);
          link.textContent = value;
          description.append(link);
        } else {
          description.textContent = value;
        }
        fields.append(term, description);
      }
      detail.querySelector("code").textContent = item.contents;
      const button = detail.querySelector(".reveal");
      if (item.generated) {
        const generated = document.createElement("details");
        generated.innerHTML = `<summary>Generated source and parse tree</summary>
          <textarea readonly aria-label="Generated source" spellcheck="false"></textarea>
          <div class="tree"></div>`;
        button.replaceWith(generated);
        const source = generated.querySelector("textarea");
        source.value = item.generated.source;
        showTree(generated.querySelector(".tree"), source, item.generated.nodes);
      } else {
        button.onclick = () => reveal(item.node);
      }
    };
  }
  rows.firstChild?.click();
}
