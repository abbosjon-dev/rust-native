// nur.js — Nur UI uchun brauzer ko'prigi (Rust/WASM ↔ DOM).
// Rust faqat raqamli tugun ID'lari va UTF-8 baytlar yuboradi; bu fayl ularni DOM amallariga aylantiradi.

export async function start(wasmUrl) {
  const nodes = [null]; // 0 — "yo'q" degani
  const freeIds = [];
  const decoder = new TextDecoder();
  const encoder = new TextEncoder();
  let wasm;

  const buffer = () => wasm.memory.buffer;
  const str = (ptr, len) => decoder.decode(new Uint8Array(buffer(), ptr, len));
  const put = (s) => {
    const bytes = encoder.encode(s);
    const ptr = wasm.nur_alloc(bytes.length);
    new Uint8Array(buffer(), ptr, bytes.length).set(bytes);
    return [ptr, bytes.length];
  };
  const keep = (node) => {
    const id = freeIds.length ? freeIds.pop() : nodes.length;
    nodes[id] = node;
    return id;
  };
  const dispatch = (callback, event) => {
    if (event.isComposing) return; // IME (masalan, kirill/xitoy) kiritish tugamagan
    const t = event.target ?? {};
    const [vp, vl] = put(typeof t.value === "string" ? t.value : "");
    const [kp, kl] = put(typeof event.key === "string" ? event.key : "");
    wasm.nur_dispatch(callback, vp, vl, kp, kl, t.checked ? 1 : 0);
  };

  const nur = {
    create_element: (p, l) => keep(document.createElement(str(p, l))),
    create_text: (p, l) => keep(document.createTextNode(str(p, l))),
    set_text: (n, p, l) => { nodes[n].nodeValue = str(p, l); },
    set_attribute: (n, kp, kl, vp, vl) => nodes[n].setAttribute(str(kp, kl), str(vp, vl)),
    remove_attribute: (n, kp, kl) => nodes[n].removeAttribute(str(kp, kl)),
    set_property: (n, kp, kl, vp, vl) => {
      const key = str(kp, kl), value = str(vp, vl);
      if (nodes[n][key] !== value) nodes[n][key] = value; // kursor joyidan sakramasin
    },
    set_bool_property: (n, kp, kl, v) => { nodes[n][str(kp, kl)] = v !== 0; },
    set_style: (n, kp, kl, vp, vl) => nodes[n].style.setProperty(str(kp, kl), str(vp, vl)),
    append_child: (parent, child) => nodes[parent].appendChild(nodes[child]),
    insert_before: (parent, child, before) => nodes[parent].insertBefore(nodes[child], nodes[before]),
    remove: (n) => nodes[n].remove(),
    listen: (n, ep, el, callback) => {
      const type = str(ep, el);
      nodes[n].addEventListener(type, (e) => {
        if (type === "submit") e.preventDefault();
        dispatch(callback, e);
      });
    },
    focus: (n) => {
      const el = nodes[n];
      queueMicrotask(() => el.isConnected && el.focus());
    },
    set_timeout: (ms, callback) => setTimeout(() => {
      const [vp, vl] = put("");
      const [kp, kl] = put("");
      wasm.nur_dispatch(callback, vp, vl, kp, kl, 0);
    }, ms),
    release: (n) => { nodes[n] = null; freeIds.push(n); },
    query: (p, l) => {
      const el = document.querySelector(str(p, l));
      return el ? keep(el) : 0;
    },
    add_stylesheet: (p, l) => {
      const style = document.createElement("style");
      style.textContent = str(p, l);
      document.head.appendChild(style);
    },
    storage_get: (kp, kl, outLen) => {
      let value = null;
      try { value = localStorage.getItem(str(kp, kl)); } catch {}
      if (value === null) return 0;
      const [ptr, len] = put(value);
      new DataView(buffer()).setUint32(outLen, len, true);
      return ptr;
    },
    storage_set: (kp, kl, vp, vl) => {
      try { localStorage.setItem(str(kp, kl), str(vp, vl)); } catch {}
    },
    log: (level, p, l) => (level === 2 ? console.error : level === 1 ? console.warn : console.log)(str(p, l)),
  };

  const imports = { nur };
  let instance;
  try {
    ({ instance } = await WebAssembly.instantiateStreaming(fetch(wasmUrl), imports));
  } catch {
    const bytes = await (await fetch(wasmUrl)).arrayBuffer();
    ({ instance } = await WebAssembly.instantiate(bytes, imports));
  }
  wasm = instance.exports;
  wasm.nur_start();
}
