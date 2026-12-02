import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { App } from './App'
import { inkdrift } from './inkdrift'
import './styles.css'

window.inkdrift = inkdrift

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
