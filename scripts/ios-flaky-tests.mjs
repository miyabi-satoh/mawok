// iPhone 版の UI テストで、失敗した後に再試行で成功したものを警告に出す (just ios-test が最後に流す)。
//   node scripts/ios-flaky-tests.mjs <結果の .xcresult>

import { execFileSync } from 'node:child_process';

const [result] = process.argv.slice(2);
const { testNodes } = JSON.parse(
	execFileSync('xcrun', ['xcresulttool', 'get', 'test-results', 'tests', '--path', result], {
		encoding: 'utf8',
		maxBuffer: 64 * 1024 * 1024
	})
);

/** 実行し直した回は、テストの下に Repetition として並ぶ */
function flakyTests(nodes) {
	return nodes.flatMap(({ nodeType, name, children = [] }) => {
		if (nodeType !== 'Test Case') return flakyTests(children);
		const runs = children.filter((child) => child.nodeType === 'Repetition');
		const failed = runs.some((run) => run.result === 'Failed');
		return failed && runs.at(-1).result === 'Passed' ? [name] : [];
	});
}

for (const name of flakyTests(testNodes)) {
	console.log(`⚠ Flaky test: ${name}`);
	if (process.env.GITHUB_ACTIONS === 'true') console.log(`::warning title=Flaky test::${name}`);
}
