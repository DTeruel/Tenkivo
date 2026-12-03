import { mount } from 'svelte';
import App from './App.svelte';
import './style.css';
if (/Android/i.test(navigator.userAgent)) {
  document.querySelector('meta[name="viewport"]')?.setAttribute('content',
    'width=device-width, initial-scale=1, minimum-scale=1, maximum-scale=1, user-scalable=no');
  document.documentElement.classList.add('reader-viewport');
  // Canvas navigation uses pointer events; suppress only the WebView's native pinch.
  const preventPagePinch = (event: TouchEvent) => {
    if (event.touches.length > 1 && event.cancelable) event.preventDefault();
  };
  for (const type of ['touchstart', 'touchmove'] as const) {
    document.addEventListener(type, preventPagePinch, { capture: true, passive: false });
  }
}
mount(App, { target: document.getElementById('app')! });
document.getElementById('startup-screen')?.remove();
