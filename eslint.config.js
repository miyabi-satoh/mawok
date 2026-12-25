import js from '@eslint/js';
import prettier from 'eslint-config-prettier';
import { defineConfig, includeIgnoreFile } from 'eslint/config';
import globals from 'globals';
import path from 'node:path';

export default defineConfig(
	includeIgnoreFile(path.resolve(import.meta.dirname, '.gitignore')),
	{ ignores: ['.claude/worktrees/**'] },
	js.configs.recommended,
	// 整形とぶつかる規則を切る。oxfmt は prettier の書き方に合わせてあるので、そのまま使える
	prettier,
	{ languageOptions: { globals: globals.node } }
);
