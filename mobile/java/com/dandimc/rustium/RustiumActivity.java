package com.dandimc.rustium;

import android.app.Activity;
import android.app.NativeActivity;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.OutputStreamWriter;
import java.io.Writer;

/**
 * NativeActivity con selector de archivos del sistema (SAF).
 *
 * Rust llama a {@link #elegirJar(Activity)} desde el launcher. El resultado
 * se copia a la carpeta privada de la app en `jar_elegido/elegido.jar`, junto
 * con el nombre visible en `jar_elegido/elegido.txt`. El launcher lee esos
 * archivos y valida que el jar traiga `terrain.png` antes de usarlo.
 */
public class RustiumActivity extends NativeActivity {
    private static final int REQ_PICK_JAR = 4317;
    private static final String DIR = "jar_elegido";
    private static final String FILE = "elegido.jar";
    private static final String META = "elegido.txt";

    public static void elegirJar(Activity activity) {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        Intent elegir = Intent.createChooser(intent, "Elegir jar de Minecraft");
        activity.startActivityForResult(elegir, REQ_PICK_JAR);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != REQ_PICK_JAR) {
            return;
        }
        if (resultCode != Activity.RESULT_OK || data == null || data.getData() == null) {
            return;
        }
        Uri uri = data.getData();
        File dir = new File(getFilesDir(), DIR);
        if (!dir.exists() && !dir.mkdirs()) {
            return;
        }
        String nombre = FILE;
        Cursor c = null;
        try {
            c = getContentResolver().query(uri, null, null, null, null);
            if (c != null && c.moveToFirst()) {
                int idx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (idx >= 0) {
                    String s = c.getString(idx);
                    if (s != null && !s.trim().isEmpty()) {
                        nombre = s.trim();
                    }
                }
            }
        } catch (Exception ignored) {
        } finally {
            if (c != null) {
                try { c.close(); } catch (Exception ignored) {}
            }
        }
        File tmp = new File(dir, "elegido.tmp");
        InputStream in = null;
        OutputStream out = null;
        try {
            in = getContentResolver().openInputStream(uri);
            if (in == null) {
                return;
            }
            out = new FileOutputStream(tmp);
            byte[] buf = new byte[65536];
            int n;
            while ((n = in.read(buf)) > 0) {
                out.write(buf, 0, n);
            }
            out.flush();
            out.close();
            out = null;
            in.close();
            in = null;
        } catch (Exception e) {
            try { if (out != null) out.close(); } catch (Exception ignored) {}
            try { if (in != null) in.close(); } catch (Exception ignored) {}
            tmp.delete();
            return;
        }
        File dst = new File(dir, FILE);
        if (!tmp.renameTo(dst)) {
            if (dst.exists()) {
                dst.delete();
            }
            if (!tmp.renameTo(dst)) {
                tmp.delete();
                return;
            }
        }
        Writer w = null;
        try {
            w = new OutputStreamWriter(new FileOutputStream(new File(dir, META)), "UTF-8");
            w.write(nombre.replace('\n', ' ').replace('\r', ' ') + "\n");
            w.close();
        } catch (Exception ignored) {
            try { if (w != null) w.close(); } catch (Exception ignored2) {}
        }
    }
}
