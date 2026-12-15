<!--
	テキストウィンドウの入力欄の右上に重ねて出す、文字の大きさのボタン。
	マウスを動かしたときだけ出し、キーを打つ・2秒動かさない・窓から出ると消す（前例は Chrome の PDF ビューアーのズームのボタン）。
	上下の列を広げず、キーで使う人の邪魔にならないため。ボタンの上にマウスがある間は消さない
-->
<script lang="ts">
	import AArrowDownIcon from '@lucide/svelte/icons/a-arrow-down';
	import AArrowUpIcon from '@lucide/svelte/icons/a-arrow-up';
	import ALargeSmallIcon from '@lucide/svelte/icons/a-large-small';
	import { Button } from '#lib/components/ui/button/index.ts';
	import {
		DEFAULT_DRAFT_FONT_SIZE,
		MAX_DRAFT_FONT_SIZE,
		MIN_DRAFT_FONT_SIZE,
		type FontSizeChange
	} from '#lib/font.ts';
	import { fontSizeKeyLabel, type Platform } from '#lib/keys.ts';
	import { m } from '#lib/paraglide/messages.js';

	let {
		size,
		platform,
		change
	}: {
		size: number;
		platform: Platform;
		/** 押したときに呼ぶ。入力欄へフォーカスを戻すのも呼ぶ側 */
		change: (action: FontSizeChange) => void;
	} = $props();

	/** マウスを止めてから消すまで */
	const HIDE_AFTER_MS = 2000;

	let visible = $state(false);
	let hovered = false;
	let timer: ReturnType<typeof setTimeout> | undefined;

	let group = $state<HTMLElement>();

	function show(event?: PointerEvent) {
		// キーで消した後に出し直したときは pointerenter が来ないので、マウスがボタンの上にあるかを動いた先で見直す
		// 押せないボタンの上では、イベントの target がボタンにならないことがあるので、:hover で見る
		if (event) hovered = group?.matches(':hover') ?? false;
		visible = true;
		clearTimeout(timer);
		timer = setTimeout(() => {
			if (!hovered) visible = false;
		}, HIDE_AFTER_MS);
	}

	function hide() {
		visible = false;
		hovered = false;
		clearTimeout(timer);
	}

	$effect(() => () => clearTimeout(timer));

	const buttons = $derived([
		{
			action: 'smaller',
			label: m.draft_font_smaller(),
			disabled: size <= MIN_DRAFT_FONT_SIZE,
			Icon: AArrowDownIcon
		},
		{
			action: 'larger',
			label: m.draft_font_larger(),
			disabled: size >= MAX_DRAFT_FONT_SIZE,
			Icon: AArrowUpIcon
		},
		{
			action: 'reset',
			label: m.draft_font_reset(),
			disabled: size === DEFAULT_DRAFT_FONT_SIZE,
			Icon: ALargeSmallIcon
		}
	] as const);
</script>

<!-- 窓から出たら消す。pointerout の relatedTarget が無いのは、窓の外へ出たとき -->
<svelte:window
	onpointermove={show}
	onkeydown={hide}
	onpointerout={(event) => {
		if (!event.relatedTarget) hide();
	}}
/>

{#if visible}
	<div
		bind:this={group}
		role="group"
		data-font-size-buttons
		class="absolute top-2 right-2 z-20 flex rounded-md border bg-background/90 shadow-sm"
		onpointerenter={() => (hovered = true)}
		onpointerleave={() => {
			hovered = false;
			show();
		}}
	>
		{#each buttons as { action, label, disabled, Icon } (action)}
			<!-- ほかのテキストウィンドウのボタンと同じく、Tab の順に入れず、説明にキーを出す -->
			<Button
				tabindex={-1}
				variant="ghost"
				size="icon-sm"
				{disabled}
				aria-label={label}
				title={m.key_hint({ label, keys: fontSizeKeyLabel(action, platform) })}
				onclick={() => change(action)}
			>
				<Icon />
			</Button>
		{/each}
	</div>
{/if}
