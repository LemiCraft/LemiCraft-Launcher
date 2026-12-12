// Screenshots of the server, shared by the home banner and the welcome screen
import { ref } from 'vue';
import scaffolds from '../assets/photos/scaffolds.jpg';
import aurora from '../assets/photos/aurora.jpg';
import pier from '../assets/photos/pier.jpg';
import windmill from '../assets/photos/windmill.jpg';
import city from '../assets/photos/city.jpg';
import friends from '../assets/photos/friends.jpg';
import harbour from '../assets/photos/harbour.jpg';
import windowView from '../assets/photos/window.jpg';
import furtown from '../assets/photos/furtown.jpg';
import nightTown from '../assets/photos/night-town.jpg';
import fountains from '../assets/photos/fountains.jpg';

// an empty author means it is not known, and no caption is shown; homeOnly stays off the welcome screen
export const PHOTOS = [
  { src: fountains, author: '', homeOnly: true },
  { src: harbour, author: 'Brandon_Holland' },
  { src: scaffolds, author: 'LlishHo' },
  { src: windowView, author: 'Brandon_Holland' },
  { src: aurora, author: 'radesy' },
  { src: furtown, author: 'Brandon_Holland' },
  { src: pier, author: 'rapier321' },
  { src: nightTown, author: 'WingedCadaver' },
  { src: windmill, author: 'LlishHo' },
  { src: city, author: 'X2Faced' },
  { src: friends, author: 'Scar_night_soul' },
];

const WELCOME = PHOTOS.filter((picture) => !picture.homeOnly);
let current = Math.floor(Math.random() * WELCOME.length);
export const photo = ref(WELCOME[current]);

export function nextPhoto() {
  current = (current + 1) % WELCOME.length;
  photo.value = WELCOME[current];
}
