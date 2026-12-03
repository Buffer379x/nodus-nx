import { mount } from 'svelte';
import './styles/base.css';
import './themes';
import App from './App.svelte';
import { app } from './lib/app.svelte';

app.paint();
mount(App, { target: document.getElementById('root')! });
app.start();
