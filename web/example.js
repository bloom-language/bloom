const samples = {
  "core.intent": "''Load the configuration.''",
  "demo.bundle": "bundle load",
  "demo.outline": "outline spec/storage.rs impl[Config] fn[load]",
  "demo.item": "load",
  "demo.chart": "flowchart { start --> finish }",
  "demo.functions": "functions load, save, reset",
  "core.spec-requirement": "req config {\n    ''Store the configuration.''\n}",
  "rust.function": "fn load() -> Config {\n    flowchart {\n        start --> done\n    }\n}",
  "rust.struct": "struct Point {\n    x: i32,\n    y: i32,\n}",
  "mermaid.flowchart": "flowchart {\n    a[Start] --> b[Finish]\n}",
  "mermaid.sequence-diagram": "sequenceDiagram {\n    Alice ->> Bob: Hello\n}",
};
const drafts = new Map();

export function selectorText(selector) {
  return selector.map(({kind,label,ordinal}) =>
    kind+"["+(label.named?.join("::") ?? "#"+label.hash)+"]"+(ordinal ? "#"+ordinal : "")
  ).join(" ");
}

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
          <button aria-pressed="true">Properties</button>
          <button aria-pressed="false">Buds</button>
          <button aria-pressed="false">Syntax</button>
        </div>
        <output aria-live="polite"></output>
      </div>
      <div class="properties"></div>
      <div class="tree" hidden></div>
      <div class="declarations" hidden></div>
    </div>`;
  const source = panel.querySelector("textarea");
  const status = panel.querySelector("output");
  const tree = panel.querySelector(".tree");
  const declarations = panel.querySelector(".declarations");
  const tabs = panel.querySelectorAll(".switch button");
  const properties = panel.querySelector(".properties");
  const views = [properties, declarations, tree];
  function select(index) {
    tabs.forEach((tab, i) => {
      tab.setAttribute("aria-pressed", i === index);
      views[i].hidden = i !== index;
    });
  }
  tabs.forEach((button, index) => button.onclick = () => select(index));
  function render(parse, text, base = 0, items = parse.declarations, revealLine) {
    status.className = parse.valid ? "valid" : "invalid";
    status.textContent = parse.valid ? "Parsed" :
      parse.diagnostics.some(d => d.candidates.length) ? "Alternatives" : "Errors";
    const records = new Map(parse.records.map(d => [d.identity, d]));
    const targets = showTree(tree, source, records, items[0], text, base, revealLine, snapshot?.source_ranges);
    const history = [];
    function inspect(item) {
      showProperties(properties, item, records, targets, child => {
        history.push(item);
        inspect(child);
        select(0);
      }, history.length ? () => inspect(history.pop()) : null, () => select(2));
    }
    inspect(items[0]);
    showBuds(declarations, items, child => {
      history.splice(0, history.length, items[0]);
      inspect(child);
      select(0);
    });
    tabs[0].onclick = () => {
      history.length = 0;
      inspect(items[0]);
      select(0);
    };
  }
  if (snapshot) {
    const { file, text, start, line, parse, items } = snapshot;
    panel.querySelector("label").textContent = file + ":" + line;
    panel.querySelector(".editor button").remove();
    source.readOnly = true;
    source.value = text;
    render(parse, text, start, items, numberedSource(source, line));
    requestAnimationFrame(() => { if (panel.isConnected) tree.firstChild?.click(); });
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
    source.parentElement.querySelector(".paint")?.remove();
    tree.replaceChildren();
    declarations.replaceChildren();
    properties.replaceChildren();
    tabs[0].onclick = () => select(0);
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
        render(result, text);
      } catch (error) {
        if (controller.signal.aborted) return;
        status.textContent = "Unavailable";
        status.className = "invalid";
        for (const view of views) view.textContent = error.message;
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

function showTree(tree, source, records, root, text, base, revealLine, ranges) {
  // Bloom uses UTF-8 bytes. Textarea selections count UTF-16 code units.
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
  // The parser sees consecutive slices without Rust comment markers.
  // Selections span the physical lines, but paint only the retained bytes.
  let local = 0;
  const pieces = ranges?.map(({start, end}) => {
    const piece = {start:local, end:local + end - start, delta:start - local};
    local = piece.end;
    return piece;
  }) ?? [{start:0, end:bytes-base, delta:base}];
  function project(start, end) {
    const parts = [];
    for (const piece of pieces) {
      if (piece.end <= start && piece !== pieces.at(-1)) continue;
      if (piece.start >= end && start !== end) break;
      const from = offsets[piece.delta + Math.max(piece.start, start)];
      const to = offsets[piece.delta + Math.min(piece.end, end)];
      parts.push([from, to]);
      if (piece.end >= end) break;
    }
    return parts;
  }
  const targets = new Map();
  const colors = [];
  function row(label, depth, start, end, classes) {
    const button = document.createElement("button");
    button.className = classes;
    button.style.paddingLeft = (8 + 14 * depth) + "px";
    button.textContent = label;
    const span = document.createElement("small");
    span.textContent = start + "–" + end;
    span.title = "UTF-8 byte range, end exclusive";
    button.append(span);
    const parts = project(start, end);
    const from = parts[0][0], to = parts.at(-1)[1];
    button.title = source.value.slice(from, Math.min(from + 100, to));
    button.onclick = () => {
      tree.querySelector(".active")?.classList.remove("active");
      button.classList.add("active");
      source.focus({preventScroll:true});
      source.setSelectionRange(from, to);
      revealLine?.(from);
    };
    tree.append(button);
    return button;
  }
  function visit(item, start, depth, alternative) {
    const end = start + item.end - item.start;
    const label = (alternative ? "Alternative · " : "") + item.kind + " #" + item.identity +
      (item.partial ? " · partial" : "");
    const button = row(label, depth, start, end, "named");
    targets.set(item.identity, button);
    for (const d of item.diagnostics) {
      row(d.message, depth+1, start+d.start, start+d.end, "problem diagnostic");
    }
    for (const s of item.syntax) {
      if (s.embedded) visit(records.get(s.embedded), start+s.start, depth+1, alternative);
      else {
        row(s.capture, depth+1, start+s.start, start+s.end, "token");
        if (!alternative) {
          for (const [from,to] of project(start+s.start, start+s.end)) colors.push([from,to,s.capture]);
        }
      }
    }
    for (const id of item.alternatives) visit(records.get(id), start, depth+1, true);
  }
  visit(root, 0, 0, false);
  paint(source, colors);
  return targets;
}

// Keep the native textarea for selection, editing and accessibility.
function paint(source, colors) {
  if (!source.parentElement.matches(".source-layer")) {
    const layer = document.createElement("div");
    layer.className = "source-layer";
    source.replaceWith(layer);
    layer.append(source);
  }
  const pre = document.createElement("pre");
  pre.className = "paint";
  pre.setAttribute("aria-hidden", "true");
  let cursor = 0;
  for (const [from,to,capture] of colors) {
    pre.append(source.value.slice(cursor,from));
    const token = document.createElement("span");
    token.dataset.capture = capture;
    token.textContent = source.value.slice(from,to);
    pre.append(token);
    cursor = to;
  }
  pre.append(source.value.slice(cursor) + "\n");
  source.before(pre);
  source.onscroll = () => {
    pre.scrollLeft = source.scrollLeft;
    pre.scrollTop = source.scrollTop;
  };
  source.onscroll();
}

function node(tag, text, className) {
  const element = document.createElement(tag);
  if (text !== undefined) element.textContent = text;
  if (className) element.className = className;
  return element;
}

function reference(item, open) {
  const button = node("button", item.kind + (item.name ? " " + item.name : ""), "reference");
  button.append(node("small", " #" + item.identity + (item.generated ? " · Generated" : "")));
  button.onclick = () => open(item);
  return button;
}

function showBuds(container, items, open) {
  const depths = new Map([[items[0].identity, -1]]);
  for (const item of items.slice(1)) {
    const depth = depths.get(item.parent) + 1;
    depths.set(item.identity, depth);
    const row = reference(item, open);
    row.style.paddingLeft = (8 + 14 * depth) + "px";
    if (depth) row.prepend("↳ ");
    container.append(row);
  }
  if (items.length === 1) container.append(node("p", "No logical buds.", "empty"));
}

function showProperties(panel, item, records, targets, open, back, showSyntax) {
  panel.replaceChildren();
  panel.scrollTop = 0;
  if (back) {
    const button = node("button", "← Back", "reveal");
    button.onclick = back;
    panel.append(button);
  }
  const header = node("div", undefined, "property-title");
  const title = item.kind.split(/[.-]/).join(" ");
  const kind = node(item.kind === "error" ? "strong" : "a", title[0].toUpperCase() + title.slice(1));
  if (item.kind !== "error") kind.href = "#/kind/" + encodeURIComponent(item.kind);
  header.append(kind);
  if (item.name) header.append(node("code", item.name));
  panel.append(header);
  for (const d of item.diagnostics) panel.append(node("p", d.message, d.level));
  function render(value) {
    if (value === null) return node("span", "None", "empty");
    if (typeof value !== "object") return node("span", String(value), "scalar");
    if (Object.hasOwn(value, "$outline")) {
      const {path,selector} = value.$outline;
      const title = [path, selectorText(selector)].filter(Boolean).join(" ");
      if (value.error) {
        const missing = node("div",title,"scalar");
        missing.append(node("p",value.error,"error"));
        return missing;
      }
      const link = node("a",title,"outline-reference");
      link.href = "#/outline/"+encodeURIComponent(path)+"/"+value.target;
      return link;
    }
    if (Object.hasOwn(value, "$declaration")) return reference(records.get(value.$declaration), open);
    if (Array.isArray(value)) {
      if (!value.length) return node("span", "None", "empty");
      const list = node("ol");
      for (const child of value) {
        const li = node("li");
        li.append(render(child));
        list.append(li);
      }
      return list;
    }
    const fields = node("dl");
    for (const [key, child] of Object.entries(value)) {
      const label = key.replaceAll("_", " ");
      const entry = node("dd");
      entry.append(render(child));
      fields.append(node("dt", label.charAt(0).toUpperCase()+label.slice(1)), entry);
    }
    return fields;
  }
  panel.append(render(item.properties));
  if (targets.has(item.identity)) {
    const button = node("button", "Show in syntax →", "reveal");
    button.onclick = () => {
      showSyntax();
      const target = targets.get(item.identity);
      target.click();
      target.scrollIntoView({block:"nearest"});
    };
    panel.append(button);
  }
  if (item.generated) {
    const generated = node("details");
    generated.innerHTML = `<summary>Generated source and syntax</summary>
      <textarea readonly aria-label="Generated source" spellcheck="false"></textarea>
      <div class="tree"></div>`;
    panel.append(generated);
    const source = generated.querySelector("textarea");
    source.value = item.generated.source;
    showTree(generated.querySelector(".tree"), source, records, item, item.generated.source, 0);
  }
  const details = node("details");
  details.append(node("summary", "Declaration details"));
  const metadata = render({
    identity: "#" + item.identity, parent: item.parent === null ? "Root" : "#" + item.parent,
    origin: item.generated ? "Generated" : "Authored",
  });
  if (item.context) {
    const link = node("a", "#" + item.context);
    link.href = "#/context/" + encodeURIComponent(item.context);
    const field = node("dd");
    field.append(link);
    metadata.append(node("dt", "Context"), field);
  }
  details.append(metadata, node("strong", "Contents"), node("pre", item.contents, "contents"));
  panel.append(details);
}
