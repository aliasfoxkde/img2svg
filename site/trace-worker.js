import { traceLikeBackup } from './trace-core.js';

self.onmessage = async (event) => {
  const { id, width, height, buffer, settings } = event.data;
  try {
    const imageData = new ImageData(new Uint8ClampedArray(buffer), width, height);
    const svg = await traceLikeBackup(imageData, settings, (layer, total) => {
      self.postMessage({ id, type: 'progress', layer, total });
    });
    self.postMessage({ id, type: 'done', svg });
  } catch (error) {
    self.postMessage({ id, type: 'error', message: error?.message || String(error) });
  }
};
