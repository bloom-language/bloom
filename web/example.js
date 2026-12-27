const samples = {
  "core.spec-requirement": "req config ''Store the configuration.''",
  "rust.function": "fn load() -> Config {\n    flowchart {\n        start --> finish\n    }\n}",
  "rust.struct": "struct Point {\n    x: i32,\n    y: i32,\n}",
  "mermaid.flowchart": "flowchart {\n    a[Start] --> b[Finish]\n}",
  "mermaid.sequence-diagram": "sequenceDiagram {\n    Alice ->> Bob: Hello\n}",
};
const drafts = new Map();

export function example(kind) {
  const panel = document.createElement("section");
  panel.className = "example";
  panel.innerHTML = `
    <div class="editor">
      <div class="bar"><label for="source">Try an example</label><button>Reset</button></div>
      <textarea id="source" placeholder="Type a declaration…" spellcheck="false"
        autocapitalize="off" autocomplete="off"></textarea>
    </div>
    <div class="result">
      <div class="bar"><h2>Parse tree</h2><output aria-live="polite"></output></div>
      <div class="tree"></div>
    </div>`;
  const source = panel.querySelector("textarea");
  const status = panel.querySelector("output");
  const tree = panel.querySelector(".tree");
  const sample = samples[kind] ?? "";
  source.value = drafts.get(kind) ?? sample;

  let timer, pending;
  function edit() {
    clearTimeout(timer);
    pending?.abort();
    const text = source.value;
    drafts.set(kind, text);
    tree.replaceChildren();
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
        showTree(tree, source, result.nodes);
      } catch (error) {
        if (controller.signal.aborted) return;
        status.textContent = "Unavailable";
        status.className = "invalid";
        tree.textContent = error.message;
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

function showTree(tree, source, nodes) {
  // Tree-sitter uses UTF-8 bytes. Textarea selections count UTF-16 code units.
  const offsets = [0];
  let bytes = 0, units = 0;
  for (const char of source.value) {
    const cp = char.codePointAt(0);
    bytes += cp < 128 ? 1 : cp < 2048 ? 2 : cp < 65536 ? 3 : 4;
    units += char.length;
    offsets[bytes] = units;
  }
  const fragment = document.createDocumentFragment();
  for (const node of nodes) {
    const row = document.createElement("button");
    row.className = node.error || node.missing ? "problem" : node.named ? "named" : "token";
    row.style.paddingLeft = (8 + 14 * node.depth) + "px";
    const from = offsets[node.start], to = offsets[node.end];
    const label = node.named ? node.kind : JSON.stringify(node.kind);
    row.textContent = (node.missing ? "Missing " : "") + (node.field ? node.field + ": " : "") + label;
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
    };
    fragment.append(row);
  }
  tree.append(fragment);
  const error = tree.querySelector(".problem");
  tree.scrollTop = error ? error.offsetTop - 48 : 0;
}
