import { contextBridge } from "electron";

contextBridge.exposeInMainWorld("orbitChat", Object.freeze({version: "0.0.1"}));
