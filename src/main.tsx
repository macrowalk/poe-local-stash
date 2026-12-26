import { createRoot } from 'react-dom/client'
import { App } from './App.tsx'
import './colors.css'
import './app.css'
import './raised.css'
import './bold.css'

createRoot(document.getElementById('root')!).render(<App />)
