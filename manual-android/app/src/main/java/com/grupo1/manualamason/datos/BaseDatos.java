package com.grupo1.manualamason.datos;

import android.content.Context;
import android.database.sqlite.SQLiteDatabase;
import android.database.sqlite.SQLiteOpenHelper;

/**
 * Base de datos SQLite del manual. Guarda todos los textos (por idioma) e imágenes que enseña la app,
 * y la estructura del manual (capítulos, apartados y bloques).
 *
 * @author Grupo 1
 */
final class BaseDatos extends SQLiteOpenHelper {

    private static final String NOMBRE = "manual.db";
    /** Versión 2: ya no existe la tabla «historial». */
    private static final int VERSION = 2;
    private static final String TABLA_ANTIGUA = "historial";

    static final String IDIOMA = "idioma";
    static final String TEXTO = "texto";
    static final String IMAGEN = "imagen";
    static final String CAPITULO = "capitulo";
    static final String SECCION = "seccion";
    static final String BLOQUE = "bloque";

    /** Tablas en el orden en que se borran (las hijas antes que las madres). */
    private static final String[] TABLAS = {BLOQUE, SECCION, CAPITULO, IMAGEN, TEXTO, IDIOMA};

    private static final String[] ESQUEMA = {
            "CREATE TABLE idioma (codigo TEXT PRIMARY KEY, nombre TEXT NOT NULL, orden INTEGER NOT NULL)",
            "CREATE TABLE texto (clave TEXT NOT NULL, idioma TEXT NOT NULL REFERENCES idioma(codigo),"
                    + " pantalla TEXT NOT NULL, valor TEXT NOT NULL, PRIMARY KEY (clave, idioma))",
            "CREATE TABLE imagen (clave TEXT PRIMARY KEY, pantalla TEXT NOT NULL, datos BLOB NOT NULL,"
                    + " mime TEXT NOT NULL, ancho INTEGER NOT NULL, alto INTEGER NOT NULL, clave_alt TEXT)",
            "CREATE TABLE capitulo (id INTEGER PRIMARY KEY, orden INTEGER NOT NULL,"
                    + " clave_titulo TEXT NOT NULL, clave_descripcion TEXT NOT NULL)",
            "CREATE TABLE seccion (id INTEGER PRIMARY KEY,"
                    + " capitulo_id INTEGER NOT NULL REFERENCES capitulo(id) ON DELETE CASCADE,"
                    + " orden INTEGER NOT NULL, clave_titulo TEXT NOT NULL, provisional INTEGER NOT NULL DEFAULT 0)",
            "CREATE TABLE bloque (id INTEGER PRIMARY KEY,"
                    + " seccion_id INTEGER NOT NULL REFERENCES seccion(id) ON DELETE CASCADE,"
                    + " orden INTEGER NOT NULL, tipo TEXT NOT NULL, clave_texto TEXT, clave_texto2 TEXT,"
                    + " clave_texto3 TEXT, clave_imagen TEXT REFERENCES imagen(clave))",
            "CREATE INDEX idx_texto_idioma ON texto (idioma, pantalla)",
            "CREATE INDEX idx_seccion_capitulo ON seccion (capitulo_id, orden)",
            "CREATE INDEX idx_bloque_seccion ON bloque (seccion_id, orden)"
    };

    BaseDatos(Context contexto) {
        super(contexto, NOMBRE, null, VERSION);
    }

    @Override
    public void onConfigure(SQLiteDatabase db) {
        db.setForeignKeyConstraintsEnabled(true);
    }

    @Override
    public void onCreate(SQLiteDatabase db) {
        for (String sentencia : ESQUEMA) {
            db.execSQL(sentencia);
        }
    }

    @Override
    public void onUpgrade(SQLiteDatabase db, int anterior, int nueva) {
        db.execSQL("DROP TABLE IF EXISTS " + TABLA_ANTIGUA);
        for (String tabla : TABLAS) {
            db.execSQL("DROP TABLE IF EXISTS " + tabla);
        }
        onCreate(db);
    }
}
