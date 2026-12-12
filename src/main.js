import { createApp } from 'vue'
import './style.css'
import App from './App.vue'
import { applyAccent, applyGlass, applyMaterial, applyTranslucent } from './store/appearance.js'
import { isMac } from './utils/platform.js'

// macOS gets its own traffic lights and rounded window, so the chrome adapts via this class
if (isMac) document.documentElement.classList.add('mac')

// The colour and the transparency come from the saved settings, put there by the backend before the first paint
applyAccent(window.__LC_ACCENT__)
applyGlass(window.__LC_GLASS__)

// Set by the backend before the page loads, so the first paint is already translucent
if (window.__LC_TRANSLUCENT__) {
  applyMaterial(window.__LC_MATERIAL__)
  applyTranslucent(true)
}

createApp(App).mount('#app')
