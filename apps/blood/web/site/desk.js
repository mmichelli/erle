// Erle's page has an app round it, and the two talk in lines, as `spec/desk-lines.txt` has them.
// Out: `window.erle.line(line)`. In: `window.erleSaid(line)`. Nothing else goes between them.

// Penpal keeps older versions of a text in the browser. Here the note is the desk's, and the browser keeps nothing.
const past = { saved() {}, left() {}, drop() {}, back() {}, tidy() {}, wipe: async () => {}, list: async () => [], one: async () => null };

// The way back to the notes.
orders.leave = () => window.close();

// The text box is there. From now on the page hears the app, and it says which note it is for:
// `window.erleNote` is a name that no other page had, and the note's name. The app puts it in the page.
function desk() {
  window.erleSaid = line => tell('desk', line);
  const [seed, name] = window.erleNote ?? ['', ''];
  tell('note', `${seed}\n${name}`);
}
