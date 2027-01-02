<script lang="ts">
  import { PATHS, type IconName } from "./icons";

  let { name }: { name: IconName } = $props();
</script>

<svg viewBox="0 0 24 24" aria-hidden="true" class={name}><path d={PATHS[name]} /></svg>

<style>
  svg {
    width: var(--size-icon);
    height: var(--size-icon);
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .grip,
  .dots,
  .pause,
  .more {
    stroke-width: 2.4;
  }
</style>
