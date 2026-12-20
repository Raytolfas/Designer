import './assets/main.css'

import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import App from './App'
import { browserApi } from './browserApi'
import { tauriApi, installTauriLinkInterceptor } from './tauriApi'

if (typeof window !== 'undefined' && !window.designerAPI) {
  if (window.__TAURI_INTERNALS__) {
    installTauriLinkInterceptor()
    window.designerAPI = tauriApi
  } else {
    window.designerAPI = browserApi
  }
}

createRoot(document.getElementById('root')).render(
  <StrictMode>
    <App />
  </StrictMode>
)
