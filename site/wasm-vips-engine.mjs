// Engine adapter over wasm-vips, libvips compiled to WebAssembly. The Vips
// factory is injected so the same adapter runs in Node (vips-node.mjs) and in a
// browser (vips-es6.js) without bundler-specific imports.
const KERNELS = new Set(['nearest', 'linear', 'cubic', 'mitchell', 'lanczos2', 'lanczos3']);

export async function createWasmVipsEngine(Vips, { concurrency = 0 } = {}) {
  const vips = await Vips();
  // libvips spawns one worker per concurrency unit and keeps per-thread buffers;
  // capping it bounds the WebAssembly heap for this opt-in comparison engine.
  if (concurrency > 0) vips.concurrency(concurrency);

  // libvips images hold native memory; replace() frees the previous stage as
  // the pipeline advances and the caller frees the last one in finally.
  const pipeline = (start) => {
    let image = start;
    return {
      get image() { return image; },
      replace(next) {
        if (next === image) return;
        image.delete();
        image = next;
      },
      dispose() { image.delete(); },
    };
  };

  return {
    name: 'wasm-vips',
    vips,
    async metadata(buffer) {
      const image = vips.Image.newFromBuffer(buffer);
      try {
        return { width: image.width, height: image.height };
      } finally {
        image.delete();
      }
    },
    async decodeToRaw(buffer, { grayscale = false, blurSigma = 0, maxDimension, kernel = 'lanczos3' } = {}) {
      const pipe = pipeline(vips.Image.newFromBuffer(buffer));
      try {
        pipe.replace(pipe.image.autorot());
        if (grayscale) {
          pipe.replace(pipe.image.colourspace('b-w'));
          // Sharp's grayscale() always yields a single band, even with alpha.
          if (pipe.image.bands > 1) pipe.replace(pipe.image.extractBand(0));
        }
        if (blurSigma > 0) pipe.replace(pipe.image.gaussblur(blurSigma));
        if (maxDimension) {
          const scale = Math.min(1, maxDimension / Math.max(pipe.image.width, pipe.image.height));
          if (scale < 1) pipe.replace(pipe.image.resize(scale, { kernel: KERNELS.has(kernel) ? kernel : 'lanczos3' }));
        }
        // Sharp's ensureAlpha() leaves 1- and 2-band images alone.
        if (!grayscale && !pipe.image.hasAlpha() && pipe.image.bands >= 3) pipe.replace(pipe.image.bandjoin(255));
        const data = pipe.image.writeToMemory();
        return { data, info: { width: pipe.image.width, height: pipe.image.height, channels: pipe.image.bands } };
      } finally {
        pipe.dispose();
      }
    },
    async rawToPng(data, width, height, channels, { pngCompression = 6 } = {}) {
      const image = vips.Image.newFromMemory(data, width, height, channels, 'uchar');
      try {
        return image.writeToBuffer('.png', { compression: pngCompression });
      } finally {
        image.delete();
      }
    },
    async svgToRaster(svg, format, { quality = 95, svgScale = 1, pngCompression = 6 } = {}) {
      const type = format.toLowerCase().replace(/^\./, '');
      const pipe = pipeline(vips.Image.svgloadBuffer(svg, { scale: svgScale }));
      try {
        if ((type === 'jpg' || type === 'jpeg') && pipe.image.hasAlpha()) pipe.replace(pipe.image.flatten({ background: [255, 255, 255] }));
        if (type === 'png') return pipe.image.writeToBuffer('.png', { compression: pngCompression });
        if (type === 'jpg' || type === 'jpeg') return pipe.image.writeToBuffer('.jpg', { Q: quality });
        if (type === 'webp') return pipe.image.writeToBuffer('.webp', { Q: quality });
        if (type === 'tiff' || type === 'tif') return pipe.image.writeToBuffer('.tiff', { Q: quality });
        throw new Error(`Unsupported raster format: ${format}`);
      } finally {
        pipe.dispose();
      }
    },
  };
}
