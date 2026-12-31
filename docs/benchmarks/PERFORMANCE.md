# Performance budget

`performance-baseline-v0.6.0.csv` records the optimized native benchmark over all 26 shipped samples. It includes image decode, vector trace, SVG rasterization, output bytes/paths, and the same PSNR, SSIM, and localized-error measures used by the quality gate.

The reference run used Linux x86_64 on an AMD Ryzen 7 5700U, rustc 1.100.1, and Node 22.23.3. Peak resident memory was 62,556 KiB. Median decode, trace, and raster times were 3.64 ms, 99.62 ms, and 23.28 ms; worst single-sample times were 17.18 ms, 704.35 ms, and 115.61 ms.

The regression gate runs the optimized benchmark serially on the same 26-sample corpus. Each sample's decode, trace, and raster stage must remain under `2 × its recorded time + 100 ms`; peak RSS must stay below 262,144 KiB (256 MiB). The generous fixed floor accommodates runner noise on short stages. The separate output-quality contract prevents a faster but lower-quality trace from passing.

Run `npm run check:performance`. This builds the release benchmark and checks the current run against the checked-in baseline and budget. To deliberately record a new baseline after reviewing a trace-quality change, build the example first and run `node scripts/check-performance-budget.mjs --record-baseline`. Review the resulting CSV, machine details, and budget before accepting it.
