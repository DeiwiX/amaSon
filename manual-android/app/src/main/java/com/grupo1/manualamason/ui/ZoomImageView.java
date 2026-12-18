package com.grupo1.manualamason.ui;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Matrix;
import android.graphics.RectF;
import android.graphics.drawable.Drawable;
import android.util.AttributeSet;
import android.view.GestureDetector;
import android.view.MotionEvent;
import android.view.ScaleGestureDetector;

import androidx.annotation.NonNull;
import androidx.appcompat.widget.AppCompatImageView;

/**
 * Imagen que se amplía con dos dedos o con doble toque y se mueve arrastrando. Sirve para leer las
 * capturas del manual en la pantalla del móvil.
 *
 * @author Grupo 1
 */
public final class ZoomImageView extends AppCompatImageView {

    private static final float ZOOM_MAXIMO = 5f;
    private static final float ZOOM_DOBLE_TOQUE = 2.5f;
    private static final float MARGEN_ZOOM = 1.05f;

    private final Matrix matriz = new Matrix();
    private final float[] valores = new float[9];
    private final RectF limites = new RectF();
    private final ScaleGestureDetector pellizco;
    private final GestureDetector gestos;
    private float escalaBase = 1f;

    public ZoomImageView(Context contexto, AttributeSet atributos) {
        super(contexto, atributos);
        setScaleType(ScaleType.MATRIX);
        pellizco = new ScaleGestureDetector(contexto, new ScaleGestureDetector.SimpleOnScaleGestureListener() {
            @Override
            public boolean onScale(@NonNull ScaleGestureDetector detector) {
                float actual = escala();
                float nueva = Math.max(escalaBase, Math.min(actual * detector.getScaleFactor(), escalaBase * ZOOM_MAXIMO));
                float factor = nueva / actual;
                matriz.postScale(factor, factor, detector.getFocusX(), detector.getFocusY());
                ajustar();
                return true;
            }
        });
        gestos = new GestureDetector(contexto, new GestureDetector.SimpleOnGestureListener() {
            @Override
            public boolean onScroll(MotionEvent inicio, @NonNull MotionEvent actual, float dx, float dy) {
                matriz.postTranslate(-dx, -dy);
                ajustar();
                return true;
            }

            @Override
            public boolean onDoubleTap(@NonNull MotionEvent evento) {
                if (escala() > escalaBase * MARGEN_ZOOM) {
                    encajar();
                } else {
                    matriz.postScale(ZOOM_DOBLE_TOQUE, ZOOM_DOBLE_TOQUE, evento.getX(), evento.getY());
                    ajustar();
                }
                return true;
            }
        });
    }

    @Override
    public void setImageBitmap(Bitmap imagen) {
        super.setImageBitmap(imagen);
        encajar();
    }

    @Override
    protected void onSizeChanged(int ancho, int alto, int anchoAntes, int altoAntes) {
        super.onSizeChanged(ancho, alto, anchoAntes, altoAntes);
        encajar();
    }

    @SuppressLint("ClickableViewAccessibility")
    @Override
    public boolean onTouchEvent(MotionEvent evento) {
        pellizco.onTouchEvent(evento);
        gestos.onTouchEvent(evento);
        return true;
    }

    /** Ajusta la imagen entera a la vista, centrada. */
    private void encajar() {
        Drawable dibujo = getDrawable();
        if (dibujo == null || getWidth() == 0 || dibujo.getIntrinsicWidth() <= 0) {
            return;
        }
        float anchoImagen = dibujo.getIntrinsicWidth();
        float altoImagen = dibujo.getIntrinsicHeight();
        escalaBase = Math.min(getWidth() / anchoImagen, getHeight() / altoImagen);
        matriz.setScale(escalaBase, escalaBase);
        matriz.postTranslate((getWidth() - anchoImagen * escalaBase) / 2f, (getHeight() - altoImagen * escalaBase) / 2f);
        setImageMatrix(matriz);
    }

    /** Impide sacar la imagen de la vista: si cabe, la centra; si no, no deja huecos en los bordes. */
    private void ajustar() {
        Drawable dibujo = getDrawable();
        if (dibujo == null) {
            return;
        }
        limites.set(0, 0, dibujo.getIntrinsicWidth(), dibujo.getIntrinsicHeight());
        matriz.mapRect(limites);
        matriz.postTranslate(desplazamiento(limites.left, limites.right, getWidth()),
                desplazamiento(limites.top, limites.bottom, getHeight()));
        setImageMatrix(matriz);
    }

    private static float desplazamiento(float inicio, float fin, int tamano) {
        float medida = fin - inicio;
        if (medida <= tamano) {
            return (tamano - medida) / 2f - inicio;
        }
        if (inicio > 0) {
            return -inicio;
        }
        return fin < tamano ? tamano - fin : 0f;
    }

    private float escala() {
        matriz.getValues(valores);
        return valores[Matrix.MSCALE_X];
    }
}
