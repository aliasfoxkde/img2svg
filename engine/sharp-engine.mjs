import sharp from 'sharp';

// The reference engine: Sharp's native libvips. Mirrors the pipeline the local
// dashboard has always used so the wasm-vips option can be compared against it.
export function createSharpEngine() {
  return {
    name: 'sharp',
    async metadata(buffer) {
      const metadata = await sharp(buffer, { failOn: 'error' }).metadata();
      return { width: metadata.width, height: metadata.height, format: metadata.format };
    },
    async decodeToRaw(buffer, { grayscale = false, blurSigma = 0, maxDimension } = {}) {
      let image = sharp(buffer, { failOn: 'error' }).rotate();
      if (grayscale) image = image.grayscale();
      if (blurSigma > 0) image = image.blur(blurSigma);
      if (maxDimension) image = image.resize({ width: maxDimension, height: maxDimension, fit: 'inside', withoutEnlargement: true });
      const { data, info } = await image.ensureAlpha().raw().toBuffer({ resolveWithObject: true });
      return { data, info: { width: info.width, height: info.height, channels: info.channels } };
    },
    async rawToPng(data, width, height, channels) {
      return sharp(data, { raw: { width, height, channels } }).png().toBuffer();
    },
    async svgToRaster(svg, format) {
      const type = format.toLowerCase().replace(/^\./, '');
      const raster = sharp(svg);
      if (type === 'png') return raster.png().toBuffer();
      if (type === 'jpg' || type === 'jpeg') return raster.flatten({ background: '#ffffff' }).jpeg({ quality: 95 }).toBuffer();
      if (type === 'webp') return raster.webp({ quality: 95 }).toBuffer();
      if (type === 'tiff' || type === 'tif') return raster.tiff({ quality: 95 }).toBuffer();
      throw new Error(`Unsupported raster format: ${format}`);
    },
  };
}
