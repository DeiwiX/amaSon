package com.grupo1.manualamason.ui;

import android.os.Bundle;
import android.view.View;

import androidx.recyclerview.widget.ConcatAdapter;
import androidx.recyclerview.widget.LinearLayoutManager;
import androidx.recyclerview.widget.RecyclerView;

import com.google.android.material.appbar.MaterialToolbar;
import com.grupo1.manualamason.databinding.ActivityListaBinding;
import com.grupo1.manualamason.modelo.Cabecera;
import com.grupo1.manualamason.modelo.Seccion;

/**
 * Capítulo del manual: su descripción y la lista de sus apartados.
 *
 * @author Grupo 1
 */
public final class CapituloActivity extends BaseActivity {

    static final String EXTRA_ID = "capitulo_id";
    static final String EXTRA_TITULO = "capitulo_titulo";
    static final String EXTRA_DESCRIPCION = "capitulo_descripcion";

    private MaterialToolbar barra;
    private View carga;
    private CabeceraAdapter cabecera;
    private SeccionAdapter secciones;

    private long capituloId;
    private String claveTitulo;
    private String claveDescripcion;

    @Override
    protected void onCreate(Bundle estado) {
        super.onCreate(estado);
        ActivityListaBinding binding = ActivityListaBinding.inflate(getLayoutInflater());
        setContentView(binding.getRoot());
        barra = binding.barra;
        carga = binding.carga;
        RecyclerView lista = binding.lista;

        capituloId = getIntent().getLongExtra(EXTRA_ID, 0);
        claveTitulo = getIntent().getStringExtra(EXTRA_TITULO);
        claveDescripcion = getIntent().getStringExtra(EXTRA_DESCRIPCION);

        prepararBarra(barra, true);
        separarDelBorde(lista);
        cabecera = new CabeceraAdapter();
        secciones = new SeccionAdapter(textos, this::abrirSeccion);
        lista.setLayoutManager(new LinearLayoutManager(this));
        lista.setAdapter(new ConcatAdapter(cabecera, secciones));
    }

    @Override
    protected void mostrar() {
        String titulo = textos.t(claveTitulo);
        ponerTitulo(barra, titulo);
        repositorio.secciones(capituloId, encontradas -> {
            carga.setVisibility(View.GONE);
            int total = encontradas == null ? 0 : encontradas.size();
            cabecera.mostrar(new Cabecera(null, null, titulo, textos.t(claveDescripcion),
                    CapituloAdapter.textoApartados(textos, total), null));
            secciones.actualizar(encontradas);
        });
    }

    private void abrirSeccion(Seccion seccion) {
        startActivity(SeccionActivity.intento(this, seccion, claveTitulo));
    }
}
