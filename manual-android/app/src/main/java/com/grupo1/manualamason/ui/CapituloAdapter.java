package com.grupo1.manualamason.ui;

import android.view.LayoutInflater;
import android.view.ViewGroup;
import android.widget.ImageView;
import android.widget.TextView;

import androidx.annotation.NonNull;
import androidx.recyclerview.widget.RecyclerView;

import com.grupo1.manualamason.databinding.ItemCapituloBinding;
import com.grupo1.manualamason.datos.Textos;
import com.grupo1.manualamason.modelo.Capitulo;
import com.grupo1.manualamason.util.Imagenes;

/**
 * Lista de capítulos del inicio, cada uno con la miniatura de su primera captura.
 *
 * @author Grupo 1
 */
public final class CapituloAdapter extends AdaptadorLista<Capitulo, CapituloAdapter.Vista> {

    private static final String LOGOTIPO = "logotipo";

    private final Textos textos;
    private final AlPulsar<Capitulo> alPulsar;

    public CapituloAdapter(Textos textos, AlPulsar<Capitulo> alPulsar) {
        this.textos = textos;
        this.alPulsar = alPulsar;
    }

    @NonNull
    @Override
    public Vista onCreateViewHolder(@NonNull ViewGroup padre, int tipo) {
        Vista vista = new Vista(ItemCapituloBinding.inflate(LayoutInflater.from(padre.getContext()), padre, false));
        vista.itemView.setOnClickListener(v -> {
            int posicion = vista.getBindingAdapterPosition();
            if (posicion != RecyclerView.NO_POSITION) {
                alPulsar.pulsado(elemento(posicion));
            }
        });
        return vista;
    }

    @Override
    public void onBindViewHolder(@NonNull Vista vista, int posicion) {
        vista.pintar(elemento(posicion), textos);
    }

    /** «1 apartado» o «N apartados». */
    static String textoApartados(Textos textos, int total) {
        return total == 1 ? textos.t("inicio_apartado") : textos.t("inicio_apartados", "n", String.valueOf(total));
    }

    static final class Vista extends RecyclerView.ViewHolder {

        private final ImageView miniatura;
        private final TextView apartados;
        private final TextView titulo;
        private final TextView descripcion;
        private final int ladoMiniatura;

        Vista(ItemCapituloBinding binding) {
            super(binding.getRoot());
            miniatura = binding.miniatura;
            apartados = binding.apartados;
            titulo = binding.titulo;
            descripcion = binding.descripcion;
            ladoMiniatura = miniatura.getLayoutParams().width;
        }

        void pintar(Capitulo capitulo, Textos textos) {
            String imagen = capitulo.getClaveImagen();
            miniatura.setScaleType(imagen != null ? ImageView.ScaleType.CENTER_CROP : ImageView.ScaleType.FIT_CENTER);
            Imagenes.cargar(miniatura, imagen != null ? imagen : LOGOTIPO, ladoMiniatura * 2);
            apartados.setText(textoApartados(textos, capitulo.getApartados()));
            titulo.setText(textos.t(capitulo.getClaveTitulo()));
            descripcion.setText(textos.t(capitulo.getClaveDescripcion()));
        }
    }
}
