<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";

  let expanded = $state(false);
  let title = $state("Cargando...");
  let artist = $state("");

  onMount(() => {
    let unlisten: (() => void) | undefined;
    listen<{ inside: boolean }>("island://hover", (event) => {
      expanded = event.payload.inside;
    }).then((stop) => (unlisten = stop));

    invoke<string>("demo_event").then((json) => {
      const envelope = JSON.parse(json);
      title = envelope.event.title;
      artist = envelope.event.artist ?? "";
    }).catch(() => {
      title = "No se pudo cargar la demo";
    });
    return () => unlisten?.();
  });
</script>

<svelte:head>
  <title>Isla Burbuja</title>
</svelte:head>

<main class:expanded>
  <div class="pill" aria-label="Isla Burbuja"></div>
  <section class="card" aria-hidden={!expanded}>
    <div class="art" aria-hidden="true">♫</div>
    <div class="track">
      <p class="eyebrow">REPRODUCIENDO AHORA</p>
      <h1>{title}</h1>
      <p class="artist">{artist}</p>
    </div>
    <div class="equalizer" aria-hidden="true"><i></i><i></i><i></i><i></i></div>
  </section>
</main>

<style>
  :global(*) { box-sizing: border-box; }
  :global(html, body) {
    width: 420px; height: 160px; margin: 0; overflow: hidden;
    background: transparent !important; color: #fff;
    font-family: Inter, ui-sans-serif, system-ui, sans-serif;
  }
  :global(body) { user-select: none; }
  main {
    position: relative; width: 420px; height: 160px; margin: 0 auto;
    display: flex; justify-content: center; align-items: flex-start;
  }
  .pill {
    position: absolute; z-index: 2; top: 0; width: 180px; height: 36px;
    background: #050505; border-radius: 0 0 20px 20px;
    transition: opacity 240ms ease;
  }
  .card {
    position: absolute; top: 0; left: 10px; width: 400px; height: 140px;
    display: flex; align-items: center; gap: 18px; padding: 48px 24px 18px;
    background: #111; border: 1px solid #292929; border-radius: 0 0 28px 28px;
    box-shadow: 0 16px 38px #0005;
    opacity: 0; transform: translateY(-10px) scale(.96); transform-origin: top center;
    transition: transform 420ms cubic-bezier(.2, .85, .25, 1.18), opacity 180ms ease;
    pointer-events: none;
  }
  .expanded .card { opacity: 1; transform: translateY(0) scale(1); }
  .expanded .pill { opacity: 0; }
  .art {
    width: 66px; height: 66px; flex: 0 0 66px; display: grid; place-items: center;
    border-radius: 18px; background: linear-gradient(140deg, #f8b65b, #b44b68 55%, #30254f);
    font-size: 34px; color: #fff;
  }
  .track { min-width: 0; }
  .eyebrow { margin: 0 0 7px; color: #9a9a9a; font-size: 9px; letter-spacing: .16em; font-weight: 700; }
  h1 { margin: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 20px; letter-spacing: -.03em; }
  .artist { margin: 4px 0 0; color: #aaa; font-size: 13px; }
  .equalizer { display: flex; align-items: center; gap: 3px; height: 26px; margin-left: auto; }
  .equalizer i { width: 3px; border-radius: 4px; background: #9c78ff; animation: pulse 650ms ease-in-out infinite alternate; }
  .equalizer i:nth-child(1) { height: 9px; }
  .equalizer i:nth-child(2) { height: 20px; animation-delay: 150ms; }
  .equalizer i:nth-child(3) { height: 14px; animation-delay: 300ms; }
  .equalizer i:nth-child(4) { height: 23px; animation-delay: 450ms; }
  @keyframes pulse { to { transform: scaleY(.42); opacity: .6; } }
  @media (prefers-reduced-motion: reduce) { *, *::before, *::after { animation-duration: .01ms !important; transition-duration: .01ms !important; } }
</style>
