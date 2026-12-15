import './base.css'
import { mount } from 'svelte'
import App from './App.svelte'
import { connect } from './app'

mount(App, { target: document.getElementById('app')! })
void connect()
if (import.meta.env.PROD && 'serviceWorker' in navigator) {
  void navigator.serviceWorker.register('/sw.js').catch(() => {})
}
