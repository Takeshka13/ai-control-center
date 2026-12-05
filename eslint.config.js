import js from "@eslint/js";
import reactHooks from "eslint-plugin-react-hooks";
import globals from "globals";
import tseslint from "typescript-eslint";

export default tseslint.config(
  {
    ignores: [
      "dist",
      "dist-mobile",
      "src-tauri/target",
      "src-tauri/gen",
      ".cargo-home",
      ".audit",
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  {
    files: ["src/**/*.{ts,tsx}", "mobile/**/*.{ts,tsx}"],
    languageOptions: { globals: globals.browser },
  },
  {
    files: ["src/**/*.{ts,tsx}", "mobile/**/*.{ts,tsx}"],
    plugins: { "react-hooks": reactHooks },
    rules: reactHooks.configs.recommended.rules,
  },
  {
    files: ["vite*.config.ts", "tests/**/*.mjs"],
    languageOptions: { globals: globals.node },
  },
  {
    files: ["mobile/public/sw.js"],
    languageOptions: { globals: globals.serviceworker },
  },
);
