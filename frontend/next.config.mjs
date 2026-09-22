// "next build" writes plain files to out/, which the Rust engine carries inside oracle.exe.
// "next dev" is only for working on the pages and passes API calls on to the engine.
const isDev = process.env.NODE_ENV === "development";
const engine = process.env.ENGINE_URL ?? "http://127.0.0.1:8000";

/** @type {import("next").NextConfig} */
const nextConfig = isDev
  ? { rewrites: async () => [{ source: "/api/:path*", destination: `${engine}/api/:path*` }] }
  : { output: "export" };

export default nextConfig;
