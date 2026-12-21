package com.grupo1.manualamason.ui;

import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.widget.TextView;

import androidx.core.graphics.Insets;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowInsetsCompat;

import com.google.android.material.appbar.MaterialToolbar;
import com.grupo1.manualamason.databinding.ActivityImagenBinding;
import com.grupo1.manualamason.util.Imagenes;

/**
 * Figura a pantalla completa con zoom, para leer bien las capturas en el móvil.
 *
 * @author Grupo 1
 */
public final class ImagenActivity extends BaseActivity {

    private static final String EXTRA_IMAGEN = "imagen_clave";
    private static final String EXTRA_PIE = "imagen_pie";

    private MaterialToolbar barra;
    private ZoomImageView imagen;
    private TextView pie;
    private String claveImagen;
    private String clavePie;

    static Intent intento(Context contexto, String claveImagen, String clavePie) {
        Intent intento = new Intent(contexto, ImagenActivity.class);
        intento.putExtra(EXTRA_IMAGEN, claveImagen);
        intento.putExtra(EXTRA_PIE, clavePie);
        return intento;
    }

    @Override
    protected void onCreate(Bundle estado) {
        super.onCreate(estado);
        ActivityImagenBinding binding = ActivityImagenBinding.inflate(getLayoutInflater());
        setContentView(binding.getRoot());
        barra = binding.barra;
        imagen = binding.imagen;
        pie = binding.pie;
        claveImagen = getIntent().getStringExtra(EXTRA_IMAGEN);
        clavePie = getIntent().getStringExtra(EXTRA_PIE);

        prepararBarra(barra, true);
        int abajo = pie.getPaddingBottom();
        ViewCompat.setOnApplyWindowInsetsListener(pie, (vista, margenes) -> {
            Insets bordes = margenes.getInsets(WindowInsetsCompat.Type.systemBars());
            vista.setPadding(vista.getPaddingLeft(), vista.getPaddingTop(), vista.getPaddingRight(), abajo + bordes.bottom);
            return margenes;
        });
    }

    @Override
    protected void mostrar() {
        String textoPie = textos.t(clavePie);
        ponerTitulo(barra, null);
        pie.setText(textoPie);
        imagen.setContentDescription(textoPie);
        Imagenes.cargar(imagen, claveImagen, getResources().getDisplayMetrics().widthPixels * 2);
    }
}
