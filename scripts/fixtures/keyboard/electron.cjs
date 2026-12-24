const { app, BrowserWindow } = require("electron");
let win;
app.whenReady().then(() => {
  win = new BrowserWindow({width: 760, height: 440, autoHideMenuBar: true});
  win.loadFile(__dirname + "/editor.html");
});
app.on("window-all-closed", () => app.quit());
