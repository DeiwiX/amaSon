package com.grupo1.manualamason.datos;

import android.content.Context;
import android.content.SharedPreferences;
import android.database.Cursor;
import android.database.sqlite.SQLiteDatabase;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;

import com.grupo1.manualamason.modelo.Bloque;
import com.grupo1.manualamason.modelo.Capitulo;
import com.grupo1.manualamason.modelo.Seccion;
import com.grupo1.manualamason.modelo.TipoBloque;

import java.text.Normalizer;
import java.util.ArrayList;
import java.util.Locale;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.regex.Pattern;

/**
 * Único punto de acceso a la base de datos. Todas las consultas van en un hilo aparte y la respuesta
 * vuelve al hilo principal, para que la interfaz no se bloquee nunca.
 *
 * @author Grupo 1
 */
public final class Repositorio {

    /** Respuesta de una consulta, entregada en el hilo principal. */
    public interface Respuesta<T> {
        void listo(T dato);
    }

    private static final String ETIQUETA_LOG = "Repositorio";
    private static final String PREFERENCIAS = "manual";
    private static final String PREFERENCIA_IDIOMA = "idioma";
    private static final Pattern ACENTOS = Pattern.compile("\\p{M}+");

    private static volatile Repositorio instancia;

    private final Context contexto;
    private final BaseDatos baseDatos;
    private final SharedPreferences preferencias;
    private final Textos textos;
    private final ExecutorService hilo = Executors.newSingleThreadExecutor();
    private final Handler principal = new Handler(Looper.getMainLooper());
    private final ArrayList<Runnable> pendientes = new ArrayList<>();
    private final ArrayList<String> codigosIdioma = new ArrayList<>();
    private final ArrayList<String> nombresIdioma = new ArrayList<>();

    private String idioma;
    private boolean listo;
    private boolean iniciando;
    private int version;

    private Repositorio(Context contexto) {
        this.contexto = contexto.getApplicationContext();
        baseDatos = new BaseDatos(this.contexto);
        preferencias = this.contexto.getSharedPreferences(PREFERENCIAS, Context.MODE_PRIVATE);
        textos = new Textos(this.contexto.getResources(), this.contexto.getPackageName());
        String delMovil = Locale.getDefault().getLanguage();
        idioma = preferencias.getString(PREFERENCIA_IDIOMA, delMovil);
    }

    public static Repositorio de(Context contexto) {
        if (instancia == null) {
            synchronized (Repositorio.class) {
                if (instancia == null) {
                    instancia = new Repositorio(contexto);
                }
            }
        }
        return instancia;
    }

    public Textos textos() {
        return textos;
    }

    /** Sube cada vez que se cargan los textos (al arrancar o al cambiar de idioma): las pantallas abiertas se redibujan. */
    public int version() {
        return version;
    }

    public String idioma() {
        return idioma;
    }

    /** Nombre del idioma al que se pasa con el botón de idioma; {@code null} si aún no se ha cargado. */
    public String nombreSiguienteIdioma() {
        if (codigosIdioma.isEmpty()) {
            return null;
        }
        return nombresIdioma.get((codigosIdioma.indexOf(idioma) + 1) % codigosIdioma.size());
    }

    // ---------------------------------------------------------------- arranque e idioma

    /** Prepara la base de datos (la llena la primera vez) y carga los textos. Llamar desde el hilo principal. */
    public void iniciar(Runnable alTerminar) {
        if (listo) {
            alTerminar.run();
            return;
        }
        pendientes.add(alTerminar);
        if (iniciando) {
            return;
        }
        iniciando = true;
        ejecutar(() -> {
            SQLiteDatabase db = baseDatos.getWritableDatabase();
            if (estaVacia(db)) {
                new Cargador(contexto).cargar(db);
            }
            leerIdiomas(db);
            textos.cargar(db, idioma);
            return Boolean.TRUE;
        }, correcto -> {
            listo = true;
            iniciando = false;
            version++;
            ArrayList<Runnable> avisar = new ArrayList<>(pendientes);
            pendientes.clear();
            for (Runnable aviso : avisar) {
                aviso.run();
            }
        });
    }

    /** Pasa al siguiente idioma, recuerda la elección y recarga los textos. */
    public void cambiarIdioma(Runnable alTerminar) {
        if (codigosIdioma.isEmpty()) {
            return;
        }
        idioma = codigosIdioma.get((codigosIdioma.indexOf(idioma) + 1) % codigosIdioma.size());
        preferencias.edit().putString(PREFERENCIA_IDIOMA, idioma).apply();
        String elegido = idioma;
        ejecutar(() -> {
            textos.cargar(baseDatos.getReadableDatabase(), elegido);
            return Boolean.TRUE;
        }, correcto -> {
            version++;
            alTerminar.run();
        });
    }

    private void leerIdiomas(SQLiteDatabase db) {
        codigosIdioma.clear();
        nombresIdioma.clear();
        try (Cursor cursor = db.rawQuery("SELECT codigo, nombre FROM idioma ORDER BY orden", null)) {
            while (cursor.moveToNext()) {
                codigosIdioma.add(cursor.getString(0));
                nombresIdioma.add(cursor.getString(1));
            }
        }
        if (!codigosIdioma.contains(idioma) && !codigosIdioma.isEmpty()) {
            idioma = codigosIdioma.get(0);
        }
    }

    private static boolean estaVacia(SQLiteDatabase db) {
        try (Cursor cursor = db.rawQuery("SELECT COUNT(*) FROM capitulo", null)) {
            return !cursor.moveToFirst() || cursor.getInt(0) == 0;
        }
    }

    // ---------------------------------------------------------------- manual

    public void capitulos(Respuesta<ArrayList<Capitulo>> respuesta) {
        ejecutar(() -> {
            ArrayList<Capitulo> lista = new ArrayList<>();
            String sql = "SELECT c.id, c.clave_titulo, c.clave_descripcion,"
                    + " (SELECT COUNT(*) FROM seccion s WHERE s.capitulo_id = c.id),"
                    + " (SELECT b.clave_imagen FROM bloque b JOIN seccion s ON s.id = b.seccion_id"
                    + "  WHERE s.capitulo_id = c.id AND b.clave_imagen IS NOT NULL ORDER BY s.orden, b.orden LIMIT 1)"
                    + " FROM capitulo c ORDER BY c.orden";
            try (Cursor cursor = baseDatos.getReadableDatabase().rawQuery(sql, null)) {
                while (cursor.moveToNext()) {
                    lista.add(new Capitulo(cursor.getLong(0), cursor.getString(1), cursor.getString(2),
                            cursor.getInt(3), cursor.getString(4)));
                }
            }
            return lista;
        }, respuesta);
    }

    public void secciones(long capituloId, Respuesta<ArrayList<Seccion>> respuesta) {
        ejecutar(() -> {
            ArrayList<Seccion> lista = new ArrayList<>();
            String sql = "SELECT id, clave_titulo, provisional FROM seccion WHERE capitulo_id = ? ORDER BY orden";
            try (Cursor cursor = baseDatos.getReadableDatabase().rawQuery(sql, argumentos(capituloId))) {
                while (cursor.moveToNext()) {
                    lista.add(new Seccion(cursor.getLong(0), cursor.getString(1), cursor.getInt(2) == 1, null, null));
                }
            }
            return lista;
        }, respuesta);
    }

    public void bloques(long seccionId, Respuesta<ArrayList<Bloque>> respuesta) {
        ejecutar(() -> {
            ArrayList<Bloque> lista = new ArrayList<>();
            String sql = "SELECT b.tipo, b.clave_texto, b.clave_texto2, b.clave_texto3, b.clave_imagen,"
                    + " IFNULL(i.ancho, 0), IFNULL(i.alto, 0)"
                    + " FROM bloque b LEFT JOIN imagen i ON i.clave = b.clave_imagen"
                    + " WHERE b.seccion_id = ? ORDER BY b.orden";
            try (Cursor cursor = baseDatos.getReadableDatabase().rawQuery(sql, argumentos(seccionId))) {
                while (cursor.moveToNext()) {
                    lista.add(new Bloque(TipoBloque.valueOf(cursor.getString(0)), cursor.getString(1),
                            cursor.getString(2), cursor.getString(3), cursor.getString(4),
                            cursor.getInt(5), cursor.getInt(6)));
                }
            }
            return lista;
        }, respuesta);
    }

    /** Apartados cuyo título o alguno de sus textos contiene lo buscado (sin distinguir tildes ni mayúsculas). */
    public void buscar(String consulta, Respuesta<ArrayList<Seccion>> respuesta) {
        String buscado = normalizar(consulta.trim());
        ejecutar(() -> {
            ArrayList<Seccion> lista = new ArrayList<>();
            String sql = "SELECT s.id, s.clave_titulo, s.provisional, c.clave_titulo,"
                    + " b.clave_texto, b.clave_texto2, b.clave_texto3"
                    + " FROM seccion s JOIN capitulo c ON c.id = s.capitulo_id"
                    + " LEFT JOIN bloque b ON b.seccion_id = s.id ORDER BY c.orden, s.orden, b.orden";
            long ultima = -1;
            try (Cursor cursor = baseDatos.getReadableDatabase().rawQuery(sql, null)) {
                while (cursor.moveToNext()) {
                    long id = cursor.getLong(0);
                    if (id == ultima) {
                        continue;
                    }
                    String encontrado = null;
                    boolean coincide = contiene(textos.t(cursor.getString(1)), buscado);
                    for (int columna = 4; !coincide && columna <= 6; columna++) {
                        String texto = textos.t(cursor.getString(columna));
                        if (contiene(texto, buscado)) {
                            coincide = true;
                            encontrado = texto;
                        }
                    }
                    if (coincide) {
                        ultima = id;
                        lista.add(new Seccion(id, cursor.getString(1), cursor.getInt(2) == 1,
                                cursor.getString(3), encontrado));
                    }
                }
            }
            return lista;
        }, respuesta);
    }

    /** Bytes de una imagen. Se llama desde el hilo que decodifica las imágenes, nunca desde el principal. */
    public byte[] leerImagen(String clave) {
        try (Cursor cursor = baseDatos.getReadableDatabase()
                .rawQuery("SELECT datos FROM imagen WHERE clave = ?", new String[]{clave})) {
            return cursor.moveToFirst() ? cursor.getBlob(0) : null;
        }
    }

    // ---------------------------------------------------------------- utilidades

    /** Ejecuta la tarea en el hilo de la base de datos y entrega el resultado en el hilo principal. */
    private <T> void ejecutar(Callable<T> tarea, Respuesta<T> respuesta) {
        hilo.execute(() -> {
            T resultado;
            try {
                resultado = tarea.call();
            } catch (Exception error) {
                Log.e(ETIQUETA_LOG, "Fallo en la base de datos", error);
                resultado = null;
            }
            T entregado = resultado;
            principal.post(() -> respuesta.listo(entregado));
        });
    }

    private static boolean contiene(String texto, String buscado) {
        return texto != null && normalizar(texto).contains(buscado);
    }

    /** Minúsculas y sin tildes, para que «guia» encuentre «Guía». */
    static String normalizar(String texto) {
        String sinAcentos = ACENTOS.matcher(Normalizer.normalize(texto, Normalizer.Form.NFD)).replaceAll("");
        return sinAcentos.toLowerCase(Locale.ROOT);
    }

    private static String[] argumentos(long id) {
        return new String[]{String.valueOf(id)};
    }
}
