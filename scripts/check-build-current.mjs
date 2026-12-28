// VM の確認でビルドを飛ばすとき、手元のビルドの後にアプリのソースが変わっていれば止める (古い版を確認しないため)。
//   node scripts/check-build-current.mjs <linux|windows> <ビルドを終えた時刻を持つファイル>
// macOS は e2e/lib/macos-install.mjs の assertBuildIsCurrent が見る

import path from 'node:path';
import { isAppSource, staleBuildMessage } from '../e2e/lib/build-freshness.mjs';

/** OS ごとの、直し方と、アプリのソースのほかに見るもの。MSIX は毎回固め直すので、固めるときに足すものは見ない */
const BUILDS = {
	linux: {
		hint: 'just deb で作り直してください',
		isPackaging: (file) => file.startsWith('packaging/linux/') || file === 'scripts/zig-cc-glibc.sh'
	},
	windows: { hint: 'just msix で作り直してください', isPackaging: () => false }
};

const [os, binary] = process.argv.slice(2);
const { hint, isPackaging } = BUILDS[os];
const message = await staleBuildMessage(path.resolve(import.meta.dirname, '..'), {
	binary,
	shownAs: binary,
	hint,
	isSource: (file) => isAppSource(file) || isPackaging(file)
});
if (message) {
	console.error(message);
	process.exitCode = 1;
}
