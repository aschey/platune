// @ts-check

import js from "@eslint/js";
import { defineConfig } from "eslint/config";
import tseslint from "typescript-eslint";
import reactHooks from "eslint-plugin-react-hooks";

// @ts-expect-error types not found
import react from "eslint-plugin-react";

export default defineConfig({
  files: ["**/*.{js,mjs,cjs,jsx,mjsx,ts,tsx,mtsx}"],
  plugins: {
    // eslint-disable-next-line @typescript-eslint/no-unsafe-assignment
    react,
  },
  settings: {
    react: {
      version: "detect",
    },
  },
  extends: [
    js.configs.recommended,
    tseslint.configs.strictTypeChecked,
    tseslint.configs.stylisticTypeChecked,
    // eslint-disable-next-line @typescript-eslint/no-unsafe-member-access
    react.configs.flat.recommended,
    // eslint-disable-next-line @typescript-eslint/no-unsafe-member-access
    react.configs.flat["jsx-runtime"],
    reactHooks.configs.flat.recommended,
  ],
  rules: {
    "@typescript-eslint/no-non-null-assertion": "off",
    "react/no-unknown-property": "off",
  },
  // eslint-disable-next-line @typescript-eslint/no-unsafe-assignment
  languageOptions: {
    // eslint-disable-next-line @typescript-eslint/no-unsafe-member-access
    ...react.configs.flat.recommended.languageOptions,
    parserOptions: {
      projectService: true,
      ecmaFeatures: {
        jsx: true,
      },
    },
  },
});
