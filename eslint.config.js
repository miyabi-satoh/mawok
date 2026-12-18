import js from '@eslint/js';
import prettier from 'eslint-config-prettier';
import { defineConfig, includeIgnoreFile } from 'eslint/config';
import globals from 'globals';
import path from 'node:path';

export default defineConfig(
	includeIgnoreFile(path.resolve(import.meta.dirname, '.gitignore')),
	{ ignores: ['.claude/worktrees/**'] },
	js.configs.recommended,
	prettier,
	{ languageOptions: { globals: { ...globals.browser, ...globals.node } } }
);
