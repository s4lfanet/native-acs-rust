import { useState } from 'react';
import { Monitor, Moon, Sun } from 'lucide-react';
import { setTheme, themeChoice, type ThemeChoice } from '../theme';
import { Menu } from './Menu';

const CHOICES: [ThemeChoice, string, typeof Sun][] = [['light', 'Terang', Sun], ['dark', 'Gelap', Moon], ['system', 'Ikuti sistem', Monitor]];

export function ThemeMenu({ buttonClass, size = 17, text, tip = true }: { buttonClass: string; size?: number; text?: boolean; tip?: boolean }) {
  const [choice, setChoice] = useState(themeChoice);
  const [, label, Icon] = CHOICES.find(([k]) => k === choice)!;
  return (
    <Menu buttonClass={buttonClass} ariaLabel={'Tema tampilan: ' + label} tip={tip ? 'Tema tampilan' : undefined} label={<><Icon size={size} strokeWidth={1.75} aria-hidden="true" />{text && <span>Tema: {label.toLowerCase()}</span>}</>}>
      {CHOICES.map(([k, name, I]) => (
        <button type="button" role="menuitemradio" aria-checked={k === choice} key={k} onClick={() => { setTheme(k); setChoice(k); }}><I size={16} aria-hidden="true" />{name}</button>
      ))}
    </Menu>
  );
}
