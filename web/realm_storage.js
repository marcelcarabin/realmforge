// Saves and settings for the browser build: localStorage, for `crates/app/src/vfs.rs`.
(function () {
    "use strict";
    const decoder = new TextDecoder();
    const latin = (ptr, len) => {
        // Values are stored as one char per byte, so any bytes round-trip.
        const bytes = new Uint8Array(wasm_memory.buffer, ptr, len);
        let s = "";
        for (let i = 0; i < bytes.length; i += 8192) {
            s += String.fromCharCode.apply(null, bytes.subarray(i, i + 8192));
        }
        return s;
    };
    const text = (ptr, len) => decoder.decode(new Uint8Array(wasm_memory.buffer, ptr, len));
    const write = (s, ptr, len, utf8) => {
        const out = new Uint8Array(wasm_memory.buffer, ptr, len);
        if (utf8) {
            out.set(new TextEncoder().encode(s).subarray(0, len));
        } else {
            for (let i = 0; i < Math.min(len, s.length); i++) out[i] = s.charCodeAt(i);
        }
    };
    const store = () => {
        try { return window.localStorage; } catch (e) { return null; }
    };
    const keysText = () => {
        const st = store();
        if (!st) return "";
        const keys = [];
        for (let i = 0; i < st.length; i++) {
            const k = st.key(i);
            if (k.startsWith("realmforge:")) keys.push(k);
        }
        return keys.join("\n");
    };
    miniquad_add_plugin({
        register_plugin: function (importObject) {
            const env = importObject.env;
            env.realm_store_len = function (kp, kl) {
                const st = store();
                const v = st && st.getItem(text(kp, kl));
                return v == null ? -1 : v.length;
            };
            env.realm_store_get = function (kp, kl, op, ol) {
                const st = store();
                const v = st && st.getItem(text(kp, kl));
                if (v != null) write(v, op, ol, false);
            };
            env.realm_store_set = function (kp, kl, vp, vl) {
                const st = store();
                if (!st) return 0;
                try { st.setItem(text(kp, kl), latin(vp, vl)); return 1; } catch (e) { return 0; }
            };
            env.realm_store_remove = function (kp, kl) {
                const st = store();
                if (st) st.removeItem(text(kp, kl));
            };
            env.realm_store_keys_len = function () {
                return new TextEncoder().encode(keysText()).length;
            };
            env.realm_store_keys = function (op, ol) {
                write(keysText(), op, ol, true);
            };
        },
        version: 1,
        name: "realm_storage",
    });
})();
