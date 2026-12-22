// JavaScript that exhausts the engine's heap, for the heap limits to stop.

const grow = (keep) => {
  for (;;) {
    // Rows are built by pushing: V8 does not deliver termination to a hot
    // loop around `new Array(n).fill(value)` for large n.
    const row = [];
    for (let index = 0; index < 1024; index += 1) {
      row.push(index);
    }
    keep.push(row);
  }
};

const external = {
  resizable: (bytes) => new ArrayBuffer(bytes, { maxByteLength: bytes }),
  resized(bytes) {
    const buffer = new ArrayBuffer(0, { maxByteLength: bytes });
    buffer.resize(bytes);
    return buffer;
  },
  wasm: (bytes) => new WebAssembly.Memory({ initial: bytes / 65536 }),
  grown(bytes) {
    const memory = new WebAssembly.Memory({ initial: 0 });
    memory.grow(bytes / 65536);
    return memory;
  },
  sharedWasm: (bytes) =>
    new WebAssembly.Memory({ initial: bytes / 65536, maximum: bytes / 65536, shared: true }),
};

globalThis.fetchletExports = {
  /** Return at once. */
  ready() {
    return "ready";
  },
  /** Grow an array of arrays until the heap is exhausted. */
  grow() {
    grow([]);
  },
  /** Catch the out-of-memory error, free the memory and carry on. */
  swallow() {
    const keep = [];
    for (;;) {
      try {
        grow(keep);
      } catch {
        keep.length = 0;
      }
    }
  },
  /** Hold memory that V8 allocates past the array buffer allocator. */
  hold(kind, count, bytes) {
    const keep = [];
    for (let index = 0; index < count; index += 1) {
      keep.push(external[kind](bytes));
    }
    return keep.length;
  },
  /** Allocate the same memory without keeping it. */
  churn(kind, count, bytes) {
    for (let index = 0; index < count; index += 1) {
      external[kind](bytes);
    }
    return count;
  },
  /** Try each way to a growable SharedArrayBuffer; name the errors. */
  growableShared(bytes) {
    const options = { maxByteLength: bytes };
    let reads = 0;
    const shifty = {
      get maxByteLength() {
        reads += 1;
        return reads === 1 ? undefined : bytes;
      },
    };
    const fixed = new SharedArrayBuffer(8);
    return [
      () => new SharedArrayBuffer(8, options),
      () => new SharedArrayBuffer.prototype.constructor(8, options),
      () => new (class extends SharedArrayBuffer {})(8, options),
      () => Reflect.construct(SharedArrayBuffer, [8, options], Object),
      () => new fixed.constructor[Symbol.species](8, options),
      () => new SharedArrayBuffer(8, shifty),
      () => fixed.slice(0, 4),
    ].map((make) => {
      try {
        const made = make();
        return made instanceof SharedArrayBuffer && !made.growable ? "fixed" : "growable";
      } catch (error) {
        return error.name;
      }
    });
  },
  /** Allocate an ArrayBuffer and report the error's name if it fails. */
  buffer(bytes) {
    try {
      return new ArrayBuffer(bytes).byteLength;
    } catch (error) {
      return error.name;
    }
  },
};
