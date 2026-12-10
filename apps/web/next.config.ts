import type { NextConfig } from "next";

const config: NextConfig = {
  reactStrictMode: true,
  // The canvas engine is plain classes with their own lifecycle; nothing here needs the dev overlay badge.
  devIndicators: false,
};

export default config;
