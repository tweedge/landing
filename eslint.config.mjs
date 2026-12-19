import js from "@eslint/js";
import globals from "globals";

export default [
  {
    ignores: ["dist/**", "target/**", "assets/favicons/**"],
  },
  js.configs.recommended,
  {
    files: ["src/js/**/*.js"],
    languageOptions: {
      ecmaVersion: "latest",
      sourceType: "script",
      globals: {
        ...globals.browser,
        ...globals.serviceworker,
        __PRECACHE__: "readonly",
      },
    },
  },
  {
    files: ["tests/js/**/*.js"],
    languageOptions: {
      ecmaVersion: "latest",
      sourceType: "commonjs",
      globals: {
        ...globals.node,
      },
    },
  },
  {
    files: ["src/js/**/*.js", "tests/js/**/*.js"],
    rules: {
      eqeqeq: ["error", "smart"],
      "no-var": "off",
      "prefer-const": "off",
    },
  },
];
