import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { openUrl } from '@tauri-apps/plugin-opener'
import { relaunch } from '@tauri-apps/plugin-process'
import { check } from '@tauri-apps/plugin-updater'
import * as ort from 'onnxruntime-web'

let cachedTauriOrtSession = null
let pendingUpdateHandle = null

const toBase64 = (bytes) => {
  const uint8 = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes)
  let binary = ''
  const chunkSize = 0x8000
  for (let i = 0; i < uint8.length; i += chunkSize) {
    binary += String.fromCharCode(...uint8.subarray(i, i + chunkSize))
  }
  return btoa(binary)
}

const createEventSubscriber = (eventName) => (callback) => {
  let unlistenFn = null
  let disposed = false
  listen(eventName, (event) => callback(event.payload)).then((unlisten) => {
    if (disposed) {
      unlisten()
    } else {
      unlistenFn = unlisten
    }
  })
  return () => {
    disposed = true
    if (unlistenFn) unlistenFn()
  }
}

export const installTauriLinkInterceptor = () => {
  if (typeof document === 'undefined') return
  document.addEventListener('click', (event) => {
    const target = event.target instanceof Element ? event.target.closest('a[href]') : null
    if (!target) return
    const href = target.getAttribute('href')
    if (href && /^https?:\/\//i.test(href)) {
      event.preventDefault()
      openUrl(href).catch((err) => console.error('Failed to open external URL:', err))
    }
  })
}

export const tauriApi = {
  isTauri: true,

  getBootstrapData: () => invoke('get_bootstrap_data'),

  saveSettings: (nextSettings) => invoke('save_settings', { nextSettings }),

  saveImage: (bytes, format) => {
    if (typeof bytes === 'string') {
      return invoke('save_image', { format, base64Data: bytes })
    }
    if (bytes && bytes.length) {
      return invoke('save_image', { format, base64Data: toBase64(bytes) })
    }
    return Promise.resolve({ saved: false, canceled: false, error: 'Missing image data.' })
  },

  saveProject: (payload) => {
    const jsonString = typeof payload === 'string' ? payload : payload?.jsonString || ''
    const filePath = typeof payload === 'object' ? payload?.filePath || null : null
    return invoke('save_project', { jsonString, filePath })
  },

  openProject: (requestedPath) => {
    const targetPath =
      typeof requestedPath === 'string'
        ? requestedPath
        : typeof requestedPath === 'object'
          ? requestedPath?.filePath || null
          : null
    return invoke('open_project', { requestedPath: targetPath })
  },

  openFile: () => invoke('open_file'),

  saveStyleFile: (payload) => {
    const jsonString = typeof payload === 'string' ? payload : payload?.jsonString || ''
    const name = typeof payload === 'object' ? payload?.name || null : null
    return invoke('save_style_file', { jsonString, name })
  },

  openStyleFile: () => invoke('open_style_file'),

  getPathForFile: (file) => file?.path || file?.name || '',

  setProjectState: (state) => {
    invoke('project_state_changed', {
      dirty: Boolean(state?.dirty),
      hasContent: Boolean(state?.hasContent)
    }).catch(() => {})
  },

  confirmAppClose: () => {
    invoke('confirm_app_close').catch(() => {})
  },

  cancelAppClose: () => {
    invoke('cancel_app_close').catch(() => {})
  },

  onAppCloseRequested: createEventSubscriber('app-close-requested'),

  onOpenFilePath: createEventSubscriber('open-file-path'),

  checkForUpdates: async () => {
    try {
      const update = await check()
      if (!update) {
        pendingUpdateHandle = null
        return { available: false }
      }
      pendingUpdateHandle = update
      return {
        available: true,
        version: update.version,
        notes: update.body || ''
      }
    } catch (err) {
      return {
        available: false,
        error: err?.message || String(err)
      }
    }
  },

  installUpdate: async () => {
    try {
      const update = pendingUpdateHandle || (await check())
      if (!update) return { installed: false }
      await update.downloadAndInstall()
      pendingUpdateHandle = null
      await relaunch()
      return { installed: true }
    } catch (err) {
      return {
        installed: false,
        error: err?.message || String(err)
      }
    }
  },

  removeBackground: async ({ tensorData }) => {
    try {
      if (!cachedTauriOrtSession) {
        if (ort.env?.wasm) {
          ort.env.wasm.numThreads = 1
        }
        let modelBuffer
        try {
          const modelUrl = new URL('./models/u2netp.onnx', window.location.href).href
          const res = await fetch(modelUrl)
          if (!res.ok) throw new Error()
          modelBuffer = await res.arrayBuffer()
        } catch {
          const fallbackRes = await fetch('models/u2netp.onnx')
          if (!fallbackRes.ok) {
            throw new Error('Failed to load ONNX model file')
          }
          modelBuffer = await fallbackRes.arrayBuffer()
        }
        cachedTauriOrtSession = await ort.InferenceSession.create(modelBuffer, {
          executionProviders: ['wasm']
        })
      }

      const floatArray =
        tensorData instanceof Float32Array ? tensorData : new Float32Array(tensorData)
      const tensor = new ort.Tensor('float32', floatArray, [1, 3, 320, 320])
      const inputName = cachedTauriOrtSession.inputNames[0] || 'input.1'
      const results = await cachedTauriOrtSession.run({ [inputName]: tensor })
      const outputName = cachedTauriOrtSession.outputNames[0] || '1959'
      const maskTensor = results[outputName]

      return {
        success: true,
        maskData: Array.from(maskTensor.data)
      }
    } catch (err) {
      console.error('Failed to remove background:', err)
      return {
        success: false,
        error: err.message
      }
    }
  }
}
