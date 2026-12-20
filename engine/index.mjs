import { createSharpEngine } from './sharp-engine.mjs';

export const ENGINE_NAMES = ['sharp', 'wasm-vips'];

let sharpEngine;
let wasmVipsEngine;

export async function getEngine(name = 'sharp') {
  if (name === 'wasm-vips') {
    wasmVipsEngine ??= (async () => {
      const [{ createWasmVipsEngine }, { default: Vips }] = await Promise.all([
        import('../site/wasm-vips-engine.mjs'),
        import('../site/vendor/wasm-vips/vips-node.mjs'),
      ]);
      // resvg is a side module: libvips dlopen()s it for SVG load/export.
      // The worker cap bounds the WebAssembly heap; raise WASM_VIPS_CONCURRENCY
      // when tracing speed matters more than memory.
      const concurrency = Number(process.env.WASM_VIPS_CONCURRENCY || 4);
      return createWasmVipsEngine(() => Vips({ dynamicLibraries: ['vips-resvg.wasm'] }), { concurrency });
    })().catch((error) => {
      wasmVipsEngine = undefined;
      throw error;
    });
    return wasmVipsEngine;
  }
  sharpEngine ??= createSharpEngine();
  return sharpEngine;
}
