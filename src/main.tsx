import React from 'react'
import ReactDOM from 'react-dom/client'
import { MotionConfig } from 'framer-motion'
import App from './App'
import { ErrorBoundary } from './components/ErrorBoundary'
import { initializeDesktopLanguage } from './i18n'
import { copySingleLineSelection } from './lib/singleLine'
import './styles/globals.css'

document.addEventListener('copy', copySingleLineSelection)

void initializeDesktopLanguage().then(() => {
  ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
    <React.StrictMode>
      <MotionConfig reducedMotion="user">
        <ErrorBoundary>
          <App />
        </ErrorBoundary>
      </MotionConfig>
    </React.StrictMode>,
  )
})
