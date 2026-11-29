import sharp from "sharp";

const src = "src-tauri/icons/icon.svg";
await sharp(src, { density: 384 }).resize(1024, 1024).png().toFile("src-tauri/icons/source-1024.png");
console.log("wrote src-tauri/icons/source-1024.png");
