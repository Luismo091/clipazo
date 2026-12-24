import '@fontsource/bai-jamjuree/latin-500.css';
import '@fontsource/bai-jamjuree/latin-600.css';
import '@fontsource/bai-jamjuree/latin-700.css';
import './estilos.css';
import { render } from 'preact';
import { App } from './App';
import { prepararApi } from './api';
import { prepararEfectos } from './efectos';

prepararEfectos();
void prepararApi().then(() => render(<App />, document.getElementById('app')!));
