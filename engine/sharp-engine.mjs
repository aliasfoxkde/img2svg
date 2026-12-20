import sharp from 'sharp';

const KERNELS = new Set(['nearest', 'linear', 'cubic', 'mitchell', 'lanczos2', 'lanczos3']);

// The reference engine: Sharp's native libvips. Mirrors the pipeline the local
// dashboard has always used so the wasm-vips option can be compared against it.
export function createSharpEngine() {
  return {
    name: 'sharp',
    async metadata(buffer) {
      const metadata = await sharp(buffer, { failOn: 'error' }).metadata();
      return { width: metadata.width, height: metadata.height, format: metadata.format };
    },
    async decodeToRaw(buffer, { grayscale = false, blurSigma = 0, maxDimension, kernel = 'lanczos3' } = {}) {
      let image = sharp(buffer, { failOn: 'error' }).rotate();
      if (grayscale) image = image.grayscale();
      if (blurSigma > 0) image = image.blur(blurSigma);
      if (maxDimension) image = image.resize({ width: maxDimension, height: maxDimension, fit: 'inside', withoutEnlargement: true, kernel: KERNELS.has(kernel) ? kernel : 'lanczos3' });
      const { data, info } = await image.ensureAlpha().raw().toBuffer({ resolveWithObject: true });
      return { data, info: { width: info.width, height: info.height, channels: info.channels } };
    },
    async rawToPng(data, width, height, channels, { pngCompression = 6 } = {}) {
      return sharp(data, { raw: { width, height, channels } }).png({ compressionLevel: pngCompression }).toBuffer();
    },
    async svgToRaster(svg, format, { quality = 95, svgScale = 1 } = {}) {
      const type = format.toLowerCase().replace(/^\./, '');
      const raster = sharp(svg, { density: Math.round(72 * svgScale) });
      if (type === 'png') return raster.png().toBuffer();
      if (type === 'jpg' || type === 'jpeg') return raster.flatten({ background: '#ffffff' }).jpeg({ quality }).toBuffer();
      if (type === 'webp') return raster.webp({ quality }).toBuffer();
      if (type === 'tiff' || type === 'tif') return raster.tiff({ quality }).toBuffer();
      throw new Error(`Unsupported raster format: ${format}`);
    },
  };
}
