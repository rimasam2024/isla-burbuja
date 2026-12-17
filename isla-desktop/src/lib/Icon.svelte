<script lang="ts">
  // Iconos propios de la isla: trazo redondeado sobre una rejilla de 24, con el color del texto.
  // Sustituyen a los emojis, que en cada sistema se dibujan con otra fuente, color y tamaño.
  type Props = { name: string; size?: number };
  let { name, size = 16 }: Props = $props();
  const paths: Record<string, string> = {
    note: '<path d="M9 18V6l10-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/>',
    phone: '<path d="M6 3.5h3l1.8 4.6-2.3 1.5a11 11 0 0 0 5.9 5.9l1.5-2.3 4.6 1.8v3A2.2 2.2 0 0 1 18.3 20 15.5 15.5 0 0 1 4 5.7 2.2 2.2 0 0 1 6 3.5z"/>',
    bell: '<path d="M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 2h-15z"/><path d="M10 21h4"/>',
    download: '<path d="M12 4v11"/><path d="M7 11l5 5 5-5"/><path d="M5 20h14"/>',
    mic: '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0"/><path d="M12 18v3"/>',
    camera: '<rect x="3" y="7" width="18" height="13" rx="3.5"/><circle cx="12" cy="13.5" r="3.4"/><path d="M9 7l1.2-3h3.6L15 7"/>',
    bluetooth: '<path d="M7 7.5l10 9-5 4.5V3l5 4.5-10 9"/>',
    usb: '<path d="M12 3v14"/><circle cx="12" cy="19.5" r="1.8"/><path d="M12 10l-4-2v3"/><path d="M12 13l4-2.5"/>',
    battery: '<rect x="2.5" y="7.5" width="16" height="9" rx="2.5"/><path d="M21 10.5v3"/><rect x="5" y="10" width="7" height="4" rx="1" fill="currentColor" stroke="none"/>',
    headphones: '<path d="M4 15v-3a8 8 0 0 1 16 0v3"/><rect x="3" y="14" width="4" height="6" rx="1.8"/><rect x="17" y="14" width="4" height="6" rx="1.8"/>',
    wifi: '<path d="M3 9.5a13 13 0 0 1 18 0"/><path d="M6 13a8.5 8.5 0 0 1 12 0"/><path d="M9 16.5a4 4 0 0 1 6 0"/><circle cx="12" cy="19.5" r=".9" fill="currentColor"/>',
    play: '<path d="M8.5 5.6v12.8a1 1 0 0 0 1.5.86l10-6.4a1 1 0 0 0 0-1.72L10 4.74a1 1 0 0 0-1.5.86z" fill="currentColor"/>',
    pause: '<rect x="6" y="5" width="4" height="14" rx="1.6" fill="currentColor" stroke="none"/><rect x="14" y="5" width="4" height="14" rx="1.6" fill="currentColor" stroke="none"/>',
    prev: '<rect x="5" y="5" width="2.4" height="14" rx="1.2" fill="currentColor" stroke="none"/><path d="M19 6.2v11.6a.8.8 0 0 1-1.24.66L9.6 12.7a.8.8 0 0 1 0-1.4l8.16-5.76A.8.8 0 0 1 19 6.2z" fill="currentColor" stroke="none"/>',
    next: '<rect x="16.6" y="5" width="2.4" height="14" rx="1.2" fill="currentColor" stroke="none"/><path d="M5 6.2v11.6a.8.8 0 0 0 1.24.66l8.16-5.76a.8.8 0 0 0 0-1.4L6.24 5.54A.8.8 0 0 0 5 6.2z" fill="currentColor" stroke="none"/>',
    volume: '<path d="M4 9.5v5h3.5l4.5 4v-13l-4.5 4z" fill="currentColor" stroke-width="1.4"/><path d="M15.5 9.2a4 4 0 0 1 0 5.6"/><path d="M18.4 6.5a8 8 0 0 1 0 11"/>',
    mute: '<path d="M4 9.5v5h3.5l4.5 4v-13l-4.5 4z" fill="currentColor" stroke-width="1.4"/><path d="M16 9.5l4.5 5"/><path d="M20.5 9.5l-4.5 5"/>',
    sun: '<circle cx="12" cy="12" r="3.6"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6L7 7M17 17l1.4 1.4M18.4 5.6L17 7M7 17l-1.4 1.4"/>',
    pin: '<path d="M9 4h6l-.8 5.5L17 13H7l2.8-3.5z"/><path d="M12 13v7"/>',
    x: '<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>',
    plus: '<path d="M12 5v14M5 12h14"/>',
    check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
    left: '<path d="M15 5l-7 7 7 7"/>',
    right: '<path d="M9 5l7 7-7 7"/>',
    up: '<path d="M5 15l7-7 7 7"/>',
    down: '<path d="M5 9l7 7 7-7"/>',
    arrow: '<path d="M7 17L17 7"/><path d="M9 7h8v8"/>',
    dot: '<circle cx="12" cy="12" r="4.5" fill="currentColor" stroke="none"/>',
  };
</script>

<svg class="icon-svg" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">{@html paths[name] ?? paths.dot}</svg>

<style>
  .icon-svg { display: block; flex: none; }
</style>
