# API and automation interfaces

All interfaces call `img2svg-core`, so image decoding, tracing, settings and exports use the same Rust implementation as the CSR app. The static GitHub Pages app does not host this API; run `img2svg-server` on a machine you control to enable HTTP requests.

## HTTP API

```sh
cargo run --locked -p img2svg-server
curl -F file=@input.png -F resolution=700 http://127.0.0.1:3000/api/v1/vectorize
```

The server binds to `127.0.0.1:3000` by default. Set `HOST=0.0.0.0` to expose it on the network, `PORT` to change the port, `IMG2SVG_ROOT` to set the repository root for samples and static files, and `IMG2SVG_SITE` to select a static web directory. Images are limited to 10 MB and 40 megapixels. At most two conversions run at once; excess requests receive `503` and can be retried. Completed job payloads are retained in memory for up to one hour and within a 64 MiB aggregate budget; older jobs may be evicted early to stay within that budget. A restart clears all jobs. The service does not persist uploaded images. When exposing the server beyond localhost, put it behind an access-control and rate-limit boundary appropriate to your network.

### Routes

| Method | Path | Description |
| --- | --- | --- |
| GET | `/api/v1/health` | Service version and health status. |
| POST | `/api/v1/vectorize` | Multipart image upload; returns a `jobId`. |
| GET | `/api/v1/vectorize?job=ID&preview=svg` | Get the job SVG. `preview=1` returns a PNG preview. With no preview option, returns ZIP. |
| POST | `/api/v1/convert` | Export a completed job in another format. JSON: `{"jobId":"…","format":"pdf"}`. |
| POST | `/api/v1/edit-svg` | Import an SVG or base64-encoded SVGZ, remove/merge color layers (paths, gradient stops, rects), and return edited JSON or export in any format. |
| GET | `/api/samples` | Sample manifest. |
| GET | `/api/sample` | Pick a sample. |
| GET | `/api/samples/{id}/image` | Fetch the sample image. |

Existing `/api/...` paths remain supported as aliases. Upload fields use any `Settings` field name described in [`settings.rs`](../crates/core/src/settings.rs), for example `resolution=700`, `palette_mode=vivid`, `tracer=layered_color`, `remove_background=true`, `recover_checkerboard=true`, or `gradient_mode=radial`. `layered_color` enables the experimental region-first tracer: it fits qualifying linear and radial gradients to segmented shapes before quantizing remaining solid regions. It can emit multiple independent gradients in one SVG. Mesh gradients are not yet fitted per shape. `quantizer` accepts `histogram`, `kmeans`, or experimental `oklab`; checkerboard recovery defaults off and targets enclosed gray grid cells in opaque images. Booleans must be `true` or `false`; enum values use lowercase names. Values are clamped to core-supported ranges, while unknown field names and invalid types return `400`. The `file` multipart field is required. Export formats: SVG, SVGZ, ZIP, PDF, EPS, DXF, PNG, JPG, WebP, TIFF and AVIF. CSS and HTML are also supported by the core exporter.

Errors use JSON `{ "error": "message", "detail": "message" }` with an HTTP status code. `413` means upload, dimensions, or output exceed limits, `415` means unsupported image data, `422` means decoding or tracing failed, `404` means the job is missing, expired, or evicted, and `503` means conversion capacity is full.

## CLI

```sh
cargo install --path crates/cli
img2svg --input input.png --output output.svg
img2svg -i input.png -o output.pdf --format pdf --settings settings.json
img2svg -i artwork.svgz -o tweaked.svg --remove-color #ff0000 --merge-color #0000ff=#00ff00
img2svg -i artwork.svg --list-colors
```

`--format` is optional and defaults to the output file extension (or SVG when there is no extension). `--settings` reads a JSON object using the same field names and defaults as the Rust `Settings` type. Passing an `.svg` or `.svgz` file to `--input` imports it directly for color removal (`--remove-color`), color merging (`--merge-color #FROM=#TO`), color listing (`--list-colors`), and re-exporting (`--scale` for raster outputs). `--version` prints the installed version and `--help` lists supported formats.

## MCP server

Build `img2svg-mcp` and configure it as a local stdio MCP server in the MCP client. It exposes two tools:

- `convert_image`: accepts a standard base64 string in `image_base64` and an optional `settings` object (10 MB / 40 MP limits). Returns SVG text.
- `edit_svg`: accepts `svg` (raw XML) or `svgz_base64` (base64-encoded gzip SVGZ), optional `remove_colors` (`["#rrggbb"]`), optional `merge_colors` (`[["#from","#to"]]`), and optional `format` (defaults to `svg`). Returns edited SVG/text or base64 for binary formats.

The server reads only data passed in the tool call and does not access filesystem paths.

Example client command:

```json
{
  "mcpServers": {
    "img2svg": {
      "command": "cargo",
      "args": ["run", "--locked", "-p", "img2svg-mcp", "--release"]
    }
  }
}
```

## API stability

`/api/v1` is the documented HTTP contract. The existing unversioned routes are retained for compatibility. New HTTP changes should be additive within v1; incompatible changes require a new version prefix. CLI options and MCP tool names are user-facing interfaces and should retain compatibility or be deprecated explicitly.
