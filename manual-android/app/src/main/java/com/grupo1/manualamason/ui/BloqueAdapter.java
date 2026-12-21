package com.grupo1.manualamason.ui;

import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.widget.ImageView;
import android.widget.TextView;

import androidx.annotation.NonNull;
import androidx.recyclerview.widget.RecyclerView;

import com.grupo1.manualamason.R;
import com.grupo1.manualamason.databinding.ItemBloqueAvisoBinding;
import com.grupo1.manualamason.databinding.ItemBloqueEtiquetaBinding;
import com.grupo1.manualamason.databinding.ItemBloqueFiguraBinding;
import com.grupo1.manualamason.databinding.ItemBloqueFilaBinding;
import com.grupo1.manualamason.databinding.ItemBloquePasoBinding;
import com.grupo1.manualamason.databinding.ItemBloquePreguntaBinding;
import com.grupo1.manualamason.databinding.ItemBloqueProblemaBinding;
import com.grupo1.manualamason.databinding.ItemBloqueSubtituloBinding;
import com.grupo1.manualamason.databinding.ItemBloqueTextoBinding;
import com.grupo1.manualamason.databinding.ItemBloqueVinetaBinding;
import com.grupo1.manualamason.datos.Textos;
import com.grupo1.manualamason.modelo.Bloque;
import com.grupo1.manualamason.modelo.TipoBloque;
import com.grupo1.manualamason.util.Imagenes;

import java.util.ArrayList;

/**
 * Dibuja un apartado del manual bloque a bloque. Cada tipo de bloque tiene su layout y todos sus
 * textos e imágenes salen de la base de datos.
 *
 * @author Grupo 1
 */
public final class BloqueAdapter extends AdaptadorLista<Bloque, BloqueAdapter.Vista> {

    private static final int ETIQUETA = 0;
    private static final int TEXTO = 1;
    private static final int SUBTITULO = 2;
    private static final int PASO = 3;
    private static final int VINETA = 4;
    private static final int AVISO = 5;
    private static final int FIGURA = 6;
    private static final int PROBLEMA = 7;
    private static final int FILA = 8;
    private static final int PREGUNTA = 9;

    private final Textos textos;
    private final AlPulsar<Bloque> alPulsarFigura;

    public BloqueAdapter(Textos textos, AlPulsar<Bloque> alPulsarFigura) {
        this.textos = textos;
        this.alPulsarFigura = alPulsarFigura;
    }

    /** Además de cambiar la lista, numera los pasos: la cuenta vuelve a 1 después de cada subtítulo. */
    @Override
    public void actualizar(ArrayList<Bloque> nuevos) {
        int numero = 0;
        if (nuevos != null) {
            for (Bloque bloque : nuevos) {
                if (bloque.getTipo() == TipoBloque.SUBTITULO) {
                    numero = 0;
                } else if (bloque.getTipo() == TipoBloque.PASO) {
                    bloque.setNumero(++numero);
                }
            }
        }
        super.actualizar(nuevos);
    }

    @Override
    public int getItemViewType(int posicion) {
        switch (elemento(posicion).getTipo()) {
            case QUIEN:
            case PARA_QUE:
            case ANTES:
                return ETIQUETA;
            case SUBTITULO:
                return SUBTITULO;
            case PASO:
                return PASO;
            case VINETA:
                return VINETA;
            case AVISO:
                return AVISO;
            case FIGURA:
                return FIGURA;
            case PROBLEMA:
                return PROBLEMA;
            case FILA:
                return FILA;
            case PREGUNTA:
                return PREGUNTA;
            default:
                return TEXTO;
        }
    }

    @NonNull
    @Override
    public Vista onCreateViewHolder(@NonNull ViewGroup padre, int tipo) {
        LayoutInflater inflador = LayoutInflater.from(padre.getContext());
        switch (tipo) {
            case ETIQUETA:
                return new VistaEtiqueta(ItemBloqueEtiquetaBinding.inflate(inflador, padre, false));
            case SUBTITULO:
                return new VistaSimple(ItemBloqueSubtituloBinding.inflate(inflador, padre, false).texto);
            case PASO:
                return new VistaPaso(ItemBloquePasoBinding.inflate(inflador, padre, false));
            case VINETA:
                return new VistaVineta(ItemBloqueVinetaBinding.inflate(inflador, padre, false));
            case AVISO:
                return new VistaAviso(ItemBloqueAvisoBinding.inflate(inflador, padre, false));
            case FIGURA:
                return crearFigura(ItemBloqueFiguraBinding.inflate(inflador, padre, false));
            case PROBLEMA:
                return new VistaProblema(ItemBloqueProblemaBinding.inflate(inflador, padre, false));
            case FILA:
                return new VistaFila(ItemBloqueFilaBinding.inflate(inflador, padre, false));
            case PREGUNTA:
                return crearPregunta(ItemBloquePreguntaBinding.inflate(inflador, padre, false));
            default:
                return new VistaSimple(ItemBloqueTextoBinding.inflate(inflador, padre, false).texto);
        }
    }

    @Override
    public void onBindViewHolder(@NonNull Vista vista, int posicion) {
        vista.pintar(elemento(posicion), textos);
    }

    private Vista crearFigura(ItemBloqueFiguraBinding binding) {
        VistaFigura vista = new VistaFigura(binding);
        vista.itemView.setOnClickListener(v -> {
            int posicion = vista.getBindingAdapterPosition();
            if (posicion != RecyclerView.NO_POSITION) {
                alPulsarFigura.pulsado(elemento(posicion));
            }
        });
        return vista;
    }

    private Vista crearPregunta(ItemBloquePreguntaBinding binding) {
        VistaPregunta vista = new VistaPregunta(binding);
        vista.itemView.setOnClickListener(v -> {
            int posicion = vista.getBindingAdapterPosition();
            if (posicion != RecyclerView.NO_POSITION) {
                Bloque bloque = elemento(posicion);
                bloque.setAbierto(!bloque.isAbierto());
                notifyItemChanged(posicion);
            }
        });
        return vista;
    }

    /** Fila de la lista que sabe pintar un bloque. */
    abstract static class Vista extends RecyclerView.ViewHolder {

        Vista(View raiz) {
            super(raiz);
        }

        abstract void pintar(Bloque bloque, Textos textos);
    }

    /** Párrafo o subtítulo: un único texto. */
    static final class VistaSimple extends Vista {

        private final TextView texto;

        VistaSimple(TextView texto) {
            super(texto);
            this.texto = texto;
        }

        @Override
        void pintar(Bloque bloque, Textos textos) {
            texto.setText(textos.t(bloque.getClaveTexto()));
        }
    }

    /** «Quién puede hacerlo», «Para qué sirve» y «Antes de empezar»: etiqueta y texto. */
    static final class VistaEtiqueta extends Vista {

        private final TextView etiqueta;
        private final TextView texto;

        VistaEtiqueta(ItemBloqueEtiquetaBinding binding) {
            super(binding.getRoot());
            etiqueta = binding.etiqueta;
            texto = binding.texto;
        }

        @Override
        void pintar(Bloque bloque, Textos textos) {
            String clave;
            switch (bloque.getTipo()) {
                case QUIEN:
                    clave = "comun_quien";
                    break;
                case PARA_QUE:
                    clave = "comun_para_que";
                    break;
                default:
                    clave = "comun_antes";
                    break;
            }
            etiqueta.setText(textos.t(clave));
            texto.setText(textos.t(bloque.getClaveTexto()));
        }
    }

    static final class VistaPaso extends Vista {

        private final TextView numero;
        private final TextView texto;

        VistaPaso(ItemBloquePasoBinding binding) {
            super(binding.getRoot());
            numero = binding.numero;
            texto = binding.texto;
        }

        @Override
        void pintar(Bloque bloque, Textos textos) {
            numero.setText(String.valueOf(bloque.getNumero()));
            texto.setText(textos.t(bloque.getClaveTexto()));
        }
    }

    static final class VistaVineta extends Vista {

        private final TextView texto;

        VistaVineta(ItemBloqueVinetaBinding binding) {
            super(binding.getRoot());
            texto = binding.texto;
        }

        @Override
        void pintar(Bloque bloque, Textos textos) {
            texto.setText(textos.t(bloque.getClaveTexto()));
        }
    }

    static final class VistaAviso extends Vista {

        private final TextView texto;

        VistaAviso(ItemBloqueAvisoBinding binding) {
            super(binding.getRoot());
            texto = binding.texto;
        }

        @Override
        void pintar(Bloque bloque, Textos textos) {
            texto.setText(textos.t(bloque.getClaveTexto()));
        }
    }

    /** Captura: se reserva su alto antes de cargarla para que la lista no dé saltos. */
    static final class VistaFigura extends Vista {

        private final ImageView imagen;
        private final TextView pie;
        private final int anchoDisponible;

        VistaFigura(ItemBloqueFiguraBinding binding) {
            super(binding.getRoot());
            imagen = binding.imagen;
            pie = binding.pie;
            int margenes = 2 * itemView.getResources().getDimensionPixelSize(R.dimen.margen);
            anchoDisponible = itemView.getResources().getDisplayMetrics().widthPixels - margenes;
        }

        @Override
        void pintar(Bloque bloque, Textos textos) {
            String textoPie = textos.t(bloque.getClaveTexto());
            ViewGroup.LayoutParams medidas = imagen.getLayoutParams();
            medidas.height = bloque.getAncho() > 0
                    ? anchoDisponible * bloque.getAlto() / bloque.getAncho()
                    : ViewGroup.LayoutParams.WRAP_CONTENT;
            imagen.setLayoutParams(medidas);
            imagen.setContentDescription(textoPie);
            Imagenes.cargar(imagen, bloque.getClaveImagen(), anchoDisponible);
            pie.setText(textoPie);
            itemView.setContentDescription(textoPie + ". " + textos.t("comun_ampliar"));
        }
    }

    /** Fila de «Qué puede salir mal». */
    static final class VistaProblema extends Vista {

        private final TextView etiquetaVes;
        private final TextView textoVes;
        private final TextView etiquetaSignifica;
        private final TextView textoSignifica;
        private final TextView etiquetaHacer;
        private final TextView textoHacer;

        VistaProblema(ItemBloqueProblemaBinding binding) {
            super(binding.getRoot());
            etiquetaVes = binding.etiquetaVes;
            textoVes = binding.textoVes;
            etiquetaSignifica = binding.etiquetaSignifica;
            textoSignifica = binding.textoSignifica;
            etiquetaHacer = binding.etiquetaHacer;
            textoHacer = binding.textoHacer;
        }

        @Override
        void pintar(Bloque bloque, Textos textos) {
            etiquetaVes.setText(textos.t("comun_ves"));
            textoVes.setText(textos.t(bloque.getClaveTexto()));
            etiquetaSignifica.setText(textos.t("comun_significa"));
            textoSignifica.setText(textos.t(bloque.getClaveTexto2()));
            etiquetaHacer.setText(textos.t("comun_hacer"));
            textoHacer.setText(textos.t(bloque.getClaveTexto3()));
        }
    }

    /** Fila de una tabla de dos columnas. */
    static final class VistaFila extends Vista {

        private final TextView columna1;
        private final TextView columna2;

        VistaFila(ItemBloqueFilaBinding binding) {
            super(binding.getRoot());
            columna1 = binding.columna1;
            columna2 = binding.columna2;
        }

        @Override
        void pintar(Bloque bloque, Textos textos) {
            columna1.setText(textos.t(bloque.getClaveTexto()));
            columna2.setText(textos.t(bloque.getClaveTexto2()));
        }
    }

    /** Pregunta frecuente: la respuesta se abre y se cierra al pulsar. */
    static final class VistaPregunta extends Vista {

        private final TextView pregunta;
        private final TextView respuesta;

        VistaPregunta(ItemBloquePreguntaBinding binding) {
            super(binding.getRoot());
            pregunta = binding.pregunta;
            respuesta = binding.respuesta;
        }

        @Override
        void pintar(Bloque bloque, Textos textos) {
            pregunta.setText(textos.t(bloque.getClaveTexto()));
            respuesta.setText(textos.t(bloque.getClaveTexto2()));
            respuesta.setVisibility(bloque.isAbierto() ? View.VISIBLE : View.GONE);
        }
    }
}
