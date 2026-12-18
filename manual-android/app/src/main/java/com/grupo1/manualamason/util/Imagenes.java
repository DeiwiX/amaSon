package com.grupo1.manualamason.util;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.os.Handler;
import android.os.Looper;
import android.util.LruCache;
import android.widget.ImageView;

import com.grupo1.manualamason.R;
import com.grupo1.manualamason.datos.Repositorio;

import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Carga las imágenes de la base de datos en segundo plano, reducidas al ancho en que se van a ver,
 * y las guarda en una caché en memoria para que las listas vayan fluidas.
 *
 * @author Grupo 1
 */
public final class Imagenes {

    private static final int HILOS = 2;
    private static final LruCache<String, Bitmap> CACHE =
            new LruCache<String, Bitmap>((int) (Runtime.getRuntime().maxMemory() / 8)) {
                @Override
                protected int sizeOf(String clave, Bitmap imagen) {
                    return imagen.getByteCount();
                }
            };
    private static final ExecutorService DECODIFICADOR = Executors.newFixedThreadPool(HILOS);
    private static final Handler PRINCIPAL = new Handler(Looper.getMainLooper());

    private Imagenes() {
    }

    /** Pone en la vista la imagen de esa clave con, como mucho, el ancho indicado en píxeles. */
    public static void cargar(ImageView vista, String clave, int ancho) {
        String id = clave + '@' + ancho;
        vista.setTag(R.id.clave_imagen, id);
        Bitmap guardada = CACHE.get(id);
        if (guardada != null) {
            vista.setImageBitmap(guardada);
            return;
        }
        vista.setImageDrawable(null);
        Repositorio repositorio = Repositorio.de(vista.getContext());
        DECODIFICADOR.execute(() -> {
            byte[] datos = repositorio.leerImagen(clave);
            Bitmap imagen = datos == null ? null : decodificar(datos, ancho);
            if (imagen != null) {
                CACHE.put(id, imagen);
            }
            PRINCIPAL.post(() -> {
                if (id.equals(vista.getTag(R.id.clave_imagen))) {
                    vista.setImageBitmap(imagen);
                }
            });
        });
    }

    /** Decodifica saltando píxeles (inSampleSize) para no cargar en memoria más de lo que se ve. */
    private static Bitmap decodificar(byte[] datos, int ancho) {
        BitmapFactory.Options opciones = new BitmapFactory.Options();
        opciones.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(datos, 0, datos.length, opciones);
        int muestreo = 1;
        while (ancho > 0 && opciones.outWidth / (muestreo * 2) >= ancho) {
            muestreo *= 2;
        }
        opciones.inJustDecodeBounds = false;
        opciones.inSampleSize = muestreo;
        return BitmapFactory.decodeByteArray(datos, 0, datos.length, opciones);
    }
}
