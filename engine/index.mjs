import { createSharpEngine } from './sharp-engine.mjs';

export const ENGINE_NAMES = ['sharp', 'wasm-vips'];

let sharpEngine;
let wasmVipsEngine;

export async function getEngine(name = 'sharp') {
  if (name === 'wasm-vips') {
    wasmVipsEngine ??= (async () => {
      const [{ createWasmVipsEngine }, { default: Vips }] = await Promise.all([
        import('./wasm-vips-engine.mjs'),
        import('../site/vendor/wasm-vips/vips-node.mjs'),
      ]);
      // resvg is a side module: libvips dlopen()s it for SVG load/export.
      return createWasmVipsEngine(() => Vips({ dynamicLibraries: ['vips-resvg.wasm'] }));
    })().catch((error) => {
      wasmVipsEngine = undefined;
      throw error;
    });
    return wasmVipsEngine;
  }
  sharpEngine ??= createSharpEngine();
  return sharpEngine;
}
