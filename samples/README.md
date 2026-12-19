# Sample image library

The sample library is grouped by image type. `manifest.json` stores each sample's label, description, provenance, and recommended tracing settings; the app loads these settings when you pick a sample. User-added images in the black-and-white, line-art, pattern, and photo folders are included in the randomized catalog.

The bird, iris, and rosette SVGs are original test artwork created for this local project. They can be used and modified under CC0. `photo/local-photo.jpg` is copied from the `image.jpg` file supplied in the project; its original source/license was not included. The other raster samples were added by the user; their source licenses were not supplied, so the manifest records that uncertainty.

The environment could not connect to external image hosts when the library was assembled, so no third-party image downloads are included. To add images, place them in a category folder here and add a manifest entry with an `id`, relative `file`, descriptive metadata, and a `settings` object. Allowed setting keys are `quantize_k`, `resolution`, `smoothing`, `simplify`, `cleanup`, `palette_mode`, `remove_background`, and `monochrome`.
