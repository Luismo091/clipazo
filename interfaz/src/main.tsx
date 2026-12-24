import '@fontsource-variable/archivo/wdth.css';
import './estilos.css';
import { render } from 'preact';
import { App } from './App';
import { prepararApi } from './api';

void prepararApi().then(() => render(<App />, document.getElementById('app')!));
