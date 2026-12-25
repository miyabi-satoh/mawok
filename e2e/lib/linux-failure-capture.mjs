// linux-run.mjs が各テストファイルの前に `--import` で読み込み、落ちた時点の様子を残すフックを掛ける (failure-hooks.mjs)
import { installFailureHooks } from './failure-hooks.mjs';
import { recordError } from './linux.mjs';

installFailureHooks(recordError, 'linux-check');
